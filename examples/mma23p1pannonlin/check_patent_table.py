"""Compare patent_table.td with the independent R fits, the log and printed cells."""
import argparse
import hashlib
import filecmp
import json
import math
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

import check_bootstrap_matrices as matrices
import check_distributed_lags as lags
from check_distributed_lags import near, rows

METHODS = ("nls", "pool", "gee", "gamma", "fe")
FIELDS = ("intercept", "elasticity", "panel_se", "bootstrap_se", "usual_se", "six_term_sum", "n")
# MMA p. 794. Keep absent entries distinct from fitted zeros.
PRINTED = (
    (2.529, .509, .055, .054, .011, None, 1730),
    (1.712, .693, .043, .047, .002, .486, 1730),
    (2.068, .560, .033, .107, .004, .460, 1730),
    (2.313, .349, .033, .119, .033, .546, 1730),
    (None, -.038, .033, .107, .033, .313, 1620),
)
GROUP = "group_scores_G_over_G_minus_1"
COVARIANCES = (
    GROUP, "rss_over_n_times_inverse_j_prime_j",
    "cluster_sandwich_g_over_g_minus_1", "model_based_poisson_information",
    GROUP, "inverse_gee_bread_fixed_scale1",
    "inverse_full_joint_observed_information", "inverse_conditional_information",
)
BOOT = ("exponential_nls", "pooled", "exchangeable_gee", "gamma_re", "conditional")


def fields(ref, name):
    return {r["field"]: float(r["value"]) for r in rows(ref / name / "reference.csv")}


def simple(ref):
    """Build independent coefficients and covariance matrices in estimation order."""
    pool = rows(ref / "pooled_poisson/reference.csv")
    gamma = fields(ref, "gamma_re_poisson")
    fe = fields(ref, "conditional_fe")
    models = {}
    for method in METHODS[:3]:
        for role, stem in (("panel", "cluster"), ("usual", "working")):
            if method == "pool":
                target = stem if stem == "cluster" else "classical"
                p = {(r["quantity"], int(r["i"]), int(r["j"])): float(r["value"])
                     for r in pool if r["mode"] == target}
                coef = [p["coefficient_value", i, 0] for i in range(2)]
                cov = [[p["covariance", i, j] for j in range(2)] for i in range(2)]
            else:
                a = fields(ref, method)
                coef = [a["intercept"], a["slope"]]
                cov = [[a[stem+"_aa"], a[stem+"_ab"]], [a[stem+"_ab"], a[stem+"_bb"]]]
            models[method + "_" + role] = (coef, cov)
    models["gamma_panel"] = ([gamma["estimate_"+s] for s in ("intercept", "slope", "lnalpha")],
                             [[gamma["covariance_"+"".join(sorted((s, t)))] for t in "abt"] for s in "abt"])
    models["fe_panel"] = ([fe["beta"]], [[1 / fe["information"]]])
    return models


def snapshots(models, actual, source, ref):
    assert [m["name"] for m in actual] == list(models)
    design = rows(ref / "lags/rows.csv")
    assert len(design) == len(source) == 1730
    for a, b in zip(source, design):
        for key in ("id", "year", "logr", "pat"):
            near(a[key], b[key], 1e-12, 0)
    for j, m in enumerate(actual):
        name = m["name"]
        ids = [i for i, row in enumerate(design) if name != "fe_panel" or row["fe"]]
        groups = [source[i]["id"] for i in ids] if name != "pool_usual" else None
        assert m["sample"] == dict(retained_indices=ids, cluster_groups=groups,
                                   total_observations=1730, dropped_observations=1730-len(ids), weights=None)
        assert m["observation_count"] == len(ids) and m["covariance"] == COVARIANCES[j]
        assert m["cluster_count"] == (346 if j in (0, 2, 4) else None)
        assert m["reference_distribution"] == "asymptotic_standard_normal"
        assert m["inference_degrees_of_freedom"] is None
        names = ["logr"] if j == 7 else ["intercept", "logr"] + (["lnalpha"] if j == 6 else [])
        assert [t["name"] for t in m["coefficients"]] == names == m["covariance_parameter_names"]
        b, v = models[name]
        assert len(b) == len(m["covariance_matrix"]) == len(names)
        for i, term in enumerate(m["coefficients"]):
            near(term["value"], b[i])
            near(term["standard_error"], math.sqrt(v[i][i]))
            assert len(m["covariance_matrix"][i]) == len(b)
            for a, other in zip(m["covariance_matrix"][i], v[i]):
                near(a, other, 1e-10)


def compare(models, work, ref, report, source):
    """Always compare against independent fits before checking printed precision."""
    log = source / "mma23p1pannonlin.txt"
    printed = log.read_text(encoding="latin1").splitlines()
    matrices.historical(log)  # hash, listed matrices, attempted and effective counts
    program = (source / "mma23p1pannonlin.do").read_bytes()
    assert hashlib.sha256(program).hexdigest() == "e4b90cc60b52585fba6485d0cc9ed79ce0b9c9fc6fd0f390a435b15ef7dd98aa"
    assert program.splitlines()[164].strip() == b"global xextra"
    output = rows(work / "patent_table.csv")
    sums = {r["name"]: r["estimate"] for r in rows(ref / "lags/contrasts.csv")}
    headers = ["method", *FIELDS, "panel_covariance"]
    assert list(output[0]) == report["headers"] == headers
    assert len(output) == len(report["rows"]) == 5
    differences = set()
    for i, name in enumerate(METHODS):
        b, v = models[name+"_panel"]
        _, u = models.get(name+"_usual", (b, v))
        slope = 0 if name == "fe" else 1
        boot = fields(ref, BOOT[i])
        assert boot["replications"] == 500
        bs = boot["bootstrap_se" if name == "fe" else "se_slope"]
        targets = [b[0] if slope else None, b[slope], math.sqrt(v[slope][slope]), bs,
                   math.sqrt(u[slope][slope]), sums.get(name), 1730 if slope else 1620]
        row = output[i]
        assert len(report["rows"][i]) == len(headers)
        record = dict(zip(headers, report["rows"][i]))
        assert row["method"] == record["method"] == name
        assert row["panel_covariance"] == record["panel_covariance"] == COVARIANCES[min(i*2, 7)]
        for key, expected, book in zip(FIELDS, targets, PRINTED[i], strict=True):
            if book is None:
                assert expected is None and row[key] == "" and record[key] is None
                continue
            near(row[key], expected)
            near(record[key], expected)
            if round(float(expected), 3) != book:
                differences.add((name, key))
        # Locate the usual and panel slopes in the historical primary output.
        panel, usual, resample = [(1032,1004,1180), (710,664,1061), (978,945,1149),
                                   (786,786,1118), (741,741,1090)][i]
        for line, key in ((panel, "panel_se"), (usual, "usual_se")):
            term, _, value, se, *_ = printed[line-1].split()
            assert term == "LOGR"
            assert round(float(value), 3) == round(float(row["elasticity"]), 3)
            assert round(float(se), 3) == round(float(row[key]), 3)
            if slope:
                intercept, _, value, *_ = printed[line].split()
                assert intercept == "_cons" and round(float(value), 3) == round(float(row["intercept"]), 3)
        term, _, used, _, _, se, *_ = printed[resample-1].split()
        assert term == "_bs_1" and int(used) == (338 if name == "gee" else 500)
        assert round(float(se), 3) == PRINTED[i][3]
    assert differences == ({("nls", "elasticity")} |
                           {(m, "bootstrap_se") for m in METHODS if m != "gamma"} |
                           {(m, "six_term_sum") for m in METHODS[1:]})
    print("Table 23.1 verified 33 numbers and two blanks. Printed matches 24 of 33 and both blanks.")
    print("Differences", sorted(differences))


def audit(work, ref, source, text):
    raw = source / "patr7079.asc"
    events = list(map(json.loads, (work / "result.json").read_text().splitlines()))
    assert all(e["schema_version"] == 1 and "error" not in e for e in events)
    def after(filename):
        (end,) = [i+1 for i, e in enumerate(events) if e["result_type"] == "ExportResult"
                  and e["data"]["path"] == filename]
        return end
    lag_end = after("lag_sums.csv")
    simple_start = after("patents.csv")
    ends = [i for i, e in enumerate(events) if e["result_type"] == "LoadResult" and i >= simple_start]
    assert len(ends) == 5
    nls_end = after("exponential_nls_bootstrap_draws.csv")
    assert lag_end < simple_start < ends[0] < ends[4] < nls_end < after("patent_table.csv") == len(events)
    lags.check(raw, work, ref / "lags", events[:lag_end])
    models = simple(ref)
    (table,) = [e["data"] for e in events[simple_start:ends[0]] if e["result_type"] == "EstimateTableResult"]
    snapshots(models, table["models"], rows(work / "patents.csv"), ref)
    assert events[-2]["result_type"] == "TableResult"
    compare(models, work, ref, events[-2]["data"], source)
    matrices.audit(work, ref, raw, source / "mma23p1pannonlin.txt", text, events[ends[0]:ends[4]])
    with TemporaryDirectory() as temp:
        path = Path(temp) / "nls.jsonl"
        path.write_text("".join(json.dumps(e, allow_nan=False)+"\n" for e in events[ends[4]:nls_end]))
        checker = Path(__file__).with_name("check_exponential_nls_bootstrap.py")
        subprocess.run([sys.executable, "-B", checker, work, ref / "draws346.csv",
                        ref / "exponential_nls", path, raw], check=True)
    if text:
        for f in ("patents_decade_prepared.csv", "patents_decade_analysis.csv", "patents.csv",
                  "lag_sums.csv", "lag_predictions.csv", "exponential_nls_bootstrap_draws.csv",
                  "patent_table.csv"):
            assert filecmp.cmp(work / f, text / f, shallow=False), f
        lines = (text / "result.text").read_text().splitlines()
        table = events[-2]["data"]
        start = lines.index("\t".join(table["headers"])) + 1
        for i, row in enumerate(table["rows"]):
            values = lines[start+i].split("\t")
            assert len(values) == len(row)
            for x, y in zip(values, row):
                if isinstance(y, str):
                    assert json.loads(x) == y
                elif y is None:
                    assert x == "NA"
                else:
                    near(x, y)
    print("Eight named reports, 34 simple covariance entries and all 2,500 resamples verified.")


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Run with assertions enabled.")
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ("work", "ref", "source"):
        parser.add_argument(arg, type=Path)
    parser.add_argument("--text", type=Path)
    audit(**vars(parser.parse_args()))

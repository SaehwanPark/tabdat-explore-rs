"""Verify the Table 23.1 lag extension against independent raw-history R fits."""
import csv
import hashlib
import json
import math
from pathlib import Path
import sys

if not __debug__:
    raise SystemExit("Run with Python assertions enabled.")

MODELS = ("pool", "gee", "gamma", "fe")
KINDS = ("PoissonResult", "PoissonGeeResult", "GammaPoissonResult", "ConditionalPoissonResult")
METHODS = ("poisson", "poisson_log_exchangeable_gee", "shared_gamma_poisson_re",
           "conditional_poisson_fe")
COV = ("cluster_sandwich_g_over_g_minus_1", "group_scores_G_over_G_minus_1",
       "inverse_full_joint_observed_information", "inverse_conditional_information")
SLOPES = ["logr"] + ["logrl" + str(i) for i in range(1, 6)]
RAW = "87525a1ae9112c235326bf3197cb57dced73c6f166d84e261395a737a390fee8"


def rows(path):
    with path.open(newline="", encoding="utf-8") as f:
        return list(csv.DictReader(f))


def near(actual, expected, absolute=1e-9, relative=1e-10):
    a, b = float(actual), float(expected)
    assert math.isfinite(a) and math.isfinite(b)
    assert abs(a - b) <= absolute + relative * abs(b), (actual, expected)


def covariance(path, matrix, names):
    with path.open(newline="") as f:
        header, *data = csv.reader(f)
    assert header == names
    assert len(matrix) == len(data) == len(names)
    for a, b in zip(matrix, data):
        assert len(a) == len(b) == len(names)
        for x, y in zip(a, b):
            near(x, y, 1e-10)
    return len(names) ** 2


def design(out, ref):
    source = rows(ref / "rows.csv")
    predictions = rows(out / "lag_predictions.csv")
    assert len(predictions) == len(source) == 1730
    columns = ["id", "year", "pat", *SLOPES]
    assert list(predictions[0]) == columns + ["fitted_" + name for name in MODELS]
    retained = []
    for i, (a, b) in enumerate(zip(predictions, source)):
        assert (int(a["id"]), int(a["year"])) == (1 + i // 5, 1975 + i % 5)
        for x in columns:
            near(a[x], b[x], 1e-12, 0)
        if b["fe"]:
            retained.append(i)
        for model in MODELS:
            y = a["fitted_" + model]
            if b[model]:
                near(y, b[model], 1e-8)
            else:
                assert model == "fe" and y == ""
    assert len(retained) == 1620 and len({i // 5 for i in retained}) == 324
    return retained


def check_model(name, j, fit, stored, indices, ref):
    n = len(indices)
    assert stored["name"] == "dl_" + name
    assert stored["covariance"] == COV[j]
    assert stored["sample"] == dict(retained_indices=indices, cluster_groups=[str(i//5+1) for i in indices],
                                    total_observations=1730, dropped_observations=1730-n, weights=None)
    assert stored["inference_degrees_of_freedom"] is None
    assert stored["reference_distribution"] == "asymptotic_standard_normal"
    assert stored["cluster_count"] == (346 if j < 2 else None)
    assert stored["cluster_variable"] == ("id" if j < 2 else None)
    near(stored["poisson_covariance_correction"], 346/345 if j < 2 else 1)
    for m in (fit, stored):
        assert m["estimator"] == METHODS[j] and m["outcome"] == "pat"
        assert m["predictors"] == SLOPES and m["observation_count"] == n
        assert m["include_intercept"] is (j != 3)
    assert fit["converged"] and fit["count_sum"] == stored["poisson_count_sum"] == 60155
    assert fit["zero_count"] == stored["poisson_zero_count"] == (227 if j == 3 else 337)
    if j:
        assert fit["group_count"] == n // 5 and fit["zero_total_group_count"] == 22
        assert fit["entity_variable"] == "id"
    else:
        assert fit["cluster"]["variable"] == "id" and fit["cluster"]["group_count"] == 346
    if name == "fe":
        assert fit["candidate_group_count"] == 346 and fit["zero_total_observation_count"] == 110

    reference = rows(ref / (name + ".csv"))
    terms = ([] if j == 3 else ["(Intercept)"]) + SLOPES + (["lnalpha"] if j == 2 else [])
    assert [t["term"] for t in reference] == terms
    if name == "gee":
        assert fit["postestimation_covariance"] == "sandwich" and fit["group_size"] == 5
        near(fit["rho"], rows(ref / "correlation.csv")[0]["rho"])
        near(fit["sandwich_correction"], 346/345)
        matrix = fit["sandwich"]["covariance"]
        count = covariance(ref / "gee_working.csv", fit["working"]["covariance"], terms)
        terms_fit = fit["sandwich"]["coefficients"]
    else:
        assert fit["covariance"] == COV[j]
        terms_fit = fit["coefficients"] + ([fit["ln_alpha"]] if j == 2 else [])
        assert fit["covariance_parameter_names"] == [x["name"] for x in terms_fit]
        matrix = fit["covariance_matrix"]
        count = 0
    count += covariance(ref / (name + "_cov.csv"), matrix, terms)
    assert matrix == stored["covariance_matrix"]
    assert stored["covariance_parameter_names"] == [s.replace("(Intercept)", "intercept") for s in terms]
    assert len(terms_fit) == len(stored["coefficients"]) == len(terms)
    for a, b, c in zip(terms_fit, reference, stored["coefficients"]):
        assert a["name"] == b["term"].replace("(Intercept)", "_cons" if j else "intercept")
        assert c["name"] == b["term"].replace("(Intercept)", "intercept")
        for m in (a, c):
            near(m["value"], b["estimate"])
            near(m["standard_error"], b["se"])
    return count, next(x["estimate"] for x in reference if x["term"] == "logr")


def check(raw, out, ref, events=None):
    assert hashlib.sha256(raw.read_bytes()).hexdigest() == RAW
    retained = design(out, ref)
    if events is None:
        events = [json.loads(s) for s in (out / "out.jsonl").read_text().splitlines()]
    assert all(e["schema_version"] == 1 and "error" not in e for e in events)
    def select(kind):
        return [e["data"] for e in events if e["result_type"] == kind]
    (table,) = select("EstimateTableResult")
    report = select("TableResult")[-1]
    assert report["headers"] == ["model", "n", "current_slope", "elasticity"]
    assert table["coefficient_table"]["row_count"] == 28
    contrasts = rows(ref / "contrasts.csv")
    exports = rows(out / "lag_sums.csv")
    assert list(exports[0]) == report["headers"]
    combinations, tests = select("LincomResult"), select("TestResult")
    for seq in (combinations, tests, exports, contrasts, table["models"], report["rows"]):
        assert len(seq) == 4
    count = 0
    for j, name in enumerate(MODELS):
        (fit,) = select(KINDS[j])
        indices = retained if name == "fe" else list(range(1730))
        entries, current = check_model(name, j, fit, table["models"][j], indices, ref)
        count += entries
        a, t, b = combinations[j], tests[j], contrasts[j]
        assert b["name"] == name and a["ci_level"] == 95
        assert a["df_residual"] is None and t["df_residual"] is None
        assert a["label"].replace("(", "").replace(")", "") == " + ".join(SLOPES)
        assert t["df"] == 5 and t["is_chi2"] is True
        assert t["constraints"] == [s + " = 0" for s in SLOPES[1:]]
        for field, col in (("estimate", "estimate"), ("standard_error", "se"),
                           ("statistic", "z"), ("ci_lower", "lower"), ("ci_upper", "upper")):
            near(a[field], b[col])
        near(t["statistic"], b["chi2"], 1e-8)
        near(a["p_value"], b["p"], 0, 1e-8)
        near(t["p_value"], b["joint_p"], 0, 1e-8)
        for model, n, slope, elasticity in (exports[j].values(), report["rows"][j]):
            assert model == "dl_" + name and int(n) == len(indices)
            near(slope, current)
            near(elasticity, b["estimate"])
    assert count == 247
    print("Verified 1,730 histories, 6,920 prediction cells, 247 covariance entries, four sums and lag tests.")


if __name__ == "__main__":
    if len(sys.argv) != 4:
        raise SystemExit("usage: check_distributed_lags.py patr7079.asc native-directory reference-directory")
    check(*map(Path, sys.argv[1:]))

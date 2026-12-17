#!/usr/bin/env python3
"""Generate the static GitHub Pages user manual in docs/manual/."""

from __future__ import annotations

import html
import json
import shutil
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BIN = ROOT / "target" / "release" / "tabdat-explore-rs"
OUT = ROOT / "docs" / "manual"
VERSION = (ROOT / "VERSION").read_text().strip()

CATEGORIES = [
    (
        "Data I/O & Persistence",
        ["use", "save", "export", "sql", "append", "join", "reshape", "collapse"],
    ),
    (
        "Data Wrangling & Labels",
        ["generate", "replace", "recode", "encode", "decode", "label", "keep", "drop", "select", "rename", "sort", "gsort", "by", "mkspline"],
    ),
    (
        "Inspection & EDA",
        ["describe", "codebook", "count", "head", "tail", "summarize", "tabulate", "correlate", "corr", "missing", "duplicates", "isid", "assert", "datasignature", "ttest", "condition"],
    ),
    (
        "Linear, IV/GMM & Systems",
        ["regress", "ivregress", "cfregress", "reg3", "sureg", "nl", "spregress"],
    ),
    (
        "Panel Data",
        ["panel", "xtreg", "xtgee", "xtlogit", "xtpoisson", "xtabond", "xtdata", "xtdes", "xtdescribe", "xtsum"],
    ),
    (
        "Binary, Multinomial & Ordered Choice",
        ["logit", "probit", "ivprobit", "fracreg", "eivlogit", "maxscore", "mlogit", "clogit", "nlogit", "ologit"],
    ),
    (
        "Count & Mixture Models",
        ["poisson", "nbreg", "zip", "zinb", "hurdle"],
    ),
    (
        "Censored, Truncated & Selection",
        ["tobit", "truncreg", "clad", "heckman"],
    ),
    (
        "Quantile & Nonparametric",
        ["qreg", "sqreg", "qregplot", "lpoly", "lowess"],
    ),
    (
        "Survival & Duration",
        ["stset", "stdescribe", "stdes", "stsum", "sts", "stcox", "streg", "stcif"],
    ),
    (
        "Causal Inference & Survey",
        ["did", "drdid", "psbalance", "psmatch", "dml", "svyset", "svy"],
    ),
    (
        "Bayesian, MI, ML & Resampling",
        ["bayes", "bayesplot", "mi", "lasso", "ridge", "elasticnet", "cvlasso", "cvridge", "cvelasticnet", "postlasso", "bootstrap"],
    ),
    (
        "Post-Estimation & Graphics",
        ["predict", "lincom", "test", "estat", "estimates", "hettest", "sktest", "line", "scatter", "bar", "histogram"],
    ),
    (
        "Session & Scripting",
        ["help", "status", "set", "run", "doctor", "exit", "quit"],
    ),
]


def load_commands() -> dict[str, str]:
    if not BIN.exists():
        raise FileNotFoundError(f"Release binary not found at {BIN}. Run cargo build --release first.")
    raw = subprocess.check_output([str(BIN), "--json", "--list-commands"], text=True)
    cmds = json.loads(raw)["data"]["commands"]
    topics: dict[str, str] = {}
    for c in cmds:
        name = c["name"]
        topic = c.get("help_topic")
        if not topic:
            topics[name] = (
                "# help\n\n`help [command]` or `?[command]`\n\n"
                "Display packaged workflow guidance or command-specific syntax and semantics."
            )
            continue
        res = subprocess.run([str(BIN), "--json", "--help-topic", topic], capture_output=True, text=True)
        if res.returncode == 0:
            topics[name] = json.loads(res.stdout)["data"]["text"]
        else:
            topics[name] = f"# {name}\n\nHelp topic unavailable."
    return topics


def md_to_simple_html(md: str) -> str:
    """Convert packaged help markdown into clean HTML without external deps."""
    lines = md.strip().splitlines()
    out: list[str] = []
    in_code = False
    para: list[str] = []

    def flush_para() -> None:
        if para:
            text = " ".join(para)
            text = format_inline(text)
            out.append(f"<p>{text}</p>")
            para.clear()

    def format_inline(s: str) -> str:
        s = html.escape(s)
        parts = s.split("`")
        for i in range(1, len(parts), 2):
            parts[i] = f"<code>{parts[i]}</code>"
        return "".join(parts)

    for line in lines:
        if line.startswith("```"):
            flush_para()
            if in_code:
                out.append("</code></pre>")
                in_code = False
            else:
                out.append("<pre><code>")
                in_code = True
            continue
        if in_code:
            out.append(html.escape(line))
            continue
        if not line.strip():
            flush_para()
            continue
        if line.startswith("# "):
            flush_para()
            continue  # title rendered by card header
        if line.startswith("## "):
            flush_para()
            out.append(f"<h5>{format_inline(line[3:])}</h5>")
            continue
        para.append(line.strip())
    flush_para()
    if in_code:
        out.append("</code></pre>")
    return "\n".join(out)


SCENARIOS = [
    {
        "id": "getting-started",
        "nav": "Getting Started",
        "badge": "Start Here",
        "title": "Getting Started with TabDat",
        "intro": "TabDat Explore Rust is a terminal-first statistical and econometrics environment inspired by Stata, backed by DuckDB and native Rust numerical solvers. You can work interactively in the REPL, run batch scripts with <code>--text</code>, or integrate via versioned <code>--json</code>.",
        "blocks": [
            (
                "1. Install or Build",
                "Download a prebuilt binary from <a href='https://github.com/SaehwanPark/tabdat-explore-rs/releases'>GitHub Releases</a>, or build from source with <code>rustup</code>:",
                """cargo build --locked --release -p tabdat-explore-rs
./target/release/tabdat-explore-rs""",
            ),
            (
                "2. Interactive REPL vs. Batch & JSON",
                "Launch <code>tabdat-explore-rs</code> with no arguments for an interactive session with Tab completion and command history. Use <code>--text</code> or <code>--json</code> for scripts:",
                """# Interactive session
tabdat-explore-rs

# Readable batch script
tabdat-explore-rs --text -f analysis.td

# One-liners sharing a single session
tabdat-explore-rs --text -c "use data.csv" -c "summarize" -c "regress y x, robust"

# Machine-readable line-delimited JSON
tabdat-explore-rs --json -c "use data.csv" -c "count" """,
            ),
            (
                "3. Loading Data & Multiline SQL",
                "TabDat loads local CSV, Parquet, and fixed-width Stata <code>.dta</code> files into an embedded DuckDB engine. You can query the active table with multiline SQL and store the result as a named table:",
                """use workers.csv
sql \"\"\"
SELECT worker, year, ln(pay) AS logpay, training, skill
FROM active
WHERE year = 1 AND pay IS NOT NULL
ORDER BY worker
\"\"\" into entry
summarize logpay training skill
save entry.dta""",
            ),
        ],
    },
    {
        "id": "scenario-eda",
        "nav": "1. Data & EDA",
        "badge": "MMA Ch. 2–3",
        "title": "Scenario 1: Data Preparation & Exploratory Analysis",
        "intro": "Before fitting any model, inspect key uniqueness, missingness, distributions, and pairwise correlations. TabDat distinguishes SQL <code>NULL</code> from finite numbers and reports excluded rows explicitly.",
        "blocks": [
            (
                "Inspect Keys, Summaries & Distributions",
                "Check panel or observation keys with <code>isid</code>, inspect missingness with <code>missing</code>, compute percentiles with <code>summarize ..., detail</code>, and plot histograms with kernel density overlays:",
                """use workers.csv
isid worker year
describe
missing pay training skill
summarize pay training skill, detail
correlate pay training skill
generate logpay = ln(pay)
histogram logpay, bins=20 density kdensity saving("logpay_hist.svg") noopen""",
            ),
            (
                "Reshape, Collapse & Export",
                "Transform tables using <code>reshape</code>, <code>collapse</code>, <code>join</code>, and export to CSV, Parquet, or labelled Stata 118 <code>.dta</code>:",
                """collapse (mean) mean_pay=pay (count) n=pay, by(year)
export yearly_means.csv""",
            ),
        ],
    },
    {
        "id": "scenario-ols-iv",
        "nav": "2. Linear & IV/GMM",
        "badge": "MMA Ch. 4",
        "title": "Scenario 2: OLS, Instrumental Variables & Weak-IV Inference",
        "intro": "Compare OLS with 2SLS and two-step GMM when a regressor is endogenous. Inspect first-stage relevance, heteroskedasticity, collinearity, and weak-instrument-robust Anderson–Rubin confidence sets.",
        "blocks": [
            (
                "OLS with Robust SEs & Diagnostics",
                "Fit OLS with HC1 robust or cluster-robust standard errors, check VIF, heteroskedasticity (<code>hettest</code>), and normality (<code>sktest</code>):",
                """use workers.csv
generate logpay = ln(pay)
sql \"\"\"SELECT * FROM active WHERE year = 1 ORDER BY worker\"\"\" into entry

regress logpay training skill, robust
estimates store ols
estat vif
hettest
sktest""",
            ),
            (
                "2SLS, Two-Step GMM & Weak-IV Diagnostics",
                "Instrument endogenous <code>training</code> with <code>offer</code>, inspect first-stage <em>F</em>-statistics, compute Anderson–Rubin confidence sets, and compare stored models side-by-side:",
                """ivregress 2sls logpay skill, endog(training) iv(offer) robust
estimates store iv
estat firststage
estat ar, null(0)
estat ar, ci
estimates table ols iv

# Two-step linear IV GMM with Hansen J test
gmm logpay skill, endog(training) iv(offer) robust
estat overid""",
            ),
            (
                "Factor Interactions & Linear Contrasts",
                "Use Stata-style factor notation <code>i.group</code>, reference levels <code>ib(2).group</code>, and two-way interactions <code>i.group##c.x</code>, then test linear combinations with <code>lincom</code> and <code>test</code>:",
                """regress logpay i.year##c.training skill, cluster(worker)
lincom training + 2.year#c.training
test 2.year 2.year#c.training""",
            ),
        ],
    },
    {
        "id": "scenario-qreg",
        "nav": "3. Quantile & Nonparametric",
        "badge": "MMA Ch. 4 & 9",
        "title": "Scenario 3: Quantile Regression & Nonparametric Smoothing",
        "intro": "Explore how covariate effects vary across the conditional distribution (MMA §4.6.4) and compare parametric fits against local polynomial regression, restricted cubic splines, and LOWESS.",
        "blocks": [
            (
                "Conditional Quantiles & Simultaneous Quantiles",
                "Estimate single quantiles with IID, robust, or cluster-robust SEs, or estimate multiple quantiles jointly with <code>sqreg</code> to test slope equality across quantiles:",
                """qreg logpay training skill, quantile(.5) robust
sqreg logpay training skill, quantiles(.1 .5 .9) seed(10001) reps(200)
test [q10]training = [q90]training""",
            ),
            (
                "Quantile Slope Plots & Nonparametric Curves",
                "Plot a slope across quantiles with bootstrap bands and an OLS reference line using <code>qregplot</code>, or fit local polynomial and LOWESS curves:",
                """qregplot logpay training skill, coefficient(training) quantiles(.1 .2 .3 .4 .5 .6 .7 .8 .9) seed(42) reps(199) saving("qreg.svg") noopen

lpoly logpay training, degree(1) bandwidth(0.5) generate(lp_fit)
lowess logpay training, gen(low_fit) tiebounds(low_lo low_hi)
mkspline sp_tr = training, cubic nknots(4)""",
            ),
        ],
    },
    {
        "id": "scenario-panel",
        "nav": "4. Panel Data",
        "badge": "MMA Ch. 21–23",
        "title": "Scenario 4: Panel Data (FE, RE, GEE & Dynamic GMM)",
        "intro": "Declare panel structure once per table, inspect participation patterns, compare within/between/random-effects estimators, test random effects vs. fixed effects (Mundlak/Hausman), and fit GEE or dynamic Arellano–Bond models.",
        "blocks": [
            (
                "Panel Declaration, Decomposition & Linear FE/RE",
                "Use <code>panel</code> to register <code>id</code> and <code>time</code>, inspect structure with <code>xtdes</code> and <code>xtsum</code>, and fit fixed/random effects with cluster-robust Mundlak tests:",
                """use workers.csv
generate logpay = ln(pay)
panel worker year
xtdes, i(worker) t(year)
xtsum logpay training, i(worker)

xtreg logpay training skill, fe cluster(worker)
estimates store fe
estat mundlak

xtreg logpay training skill, re cluster(worker)
estimates store re
estimates table fe re""",
            ),
            (
                "GEE, Nonlinear Panels & Dynamic Panel GMM",
                "Fit population-averaged GEE models with exchangeable or AR(1) working correlation, conditional fixed-effects logit/Poisson, or Arellano–Bond difference/system GMM:",
                """xtgee logpay training skill, i(worker) t(year) family(gaussian) corr(ar1) robust
xtlogit promoted training skill, fe
xtpoisson visits training skill, fe
xtabond logpay training, lags(1) twostep vce(robust)""",
            ),
        ],
    },
    {
        "id": "scenario-choice",
        "nav": "5. Binary & Choice",
        "badge": "MMA Ch. 14–15",
        "title": "Scenario 5: Binary, Multinomial & Ordered Choice Models",
        "intro": "Estimate logit, probit, IV probit, fractional response, multinomial/conditional/nested logit, and ordered logit models, complete with average marginal effects, discrete changes, and specification tests.",
        "blocks": [
            (
                "Binary Logit/Probit, Marginal Effects & Calibration",
                "Compute product-rule average marginal effects (AMEs), 0/1 discrete probability changes, Hosmer–Lemeshow goodness-of-fit, and predicted probabilities:",
                """logit promoted offer skill, robust
estat margins
estat gof, group(8)
estat classification
predict p_hat, pr""",
            ),
            (
                "Multinomial, Conditional & Ordered Choice",
                "Model unordered or ordered discrete outcomes, compute own- and cross-alternative effects, and test Independence of Irrelevant Alternatives (IIA) or proportional odds:",
                """mlogit mode price catch income, baseoutcome(1)
estat margins
estat iia, omit(2)

ologit visit_cat age income chronic
estat brant""",
            ),
        ],
    },
    {
        "id": "scenario-count",
        "nav": "6. Count & Hurdle",
        "badge": "MMA Ch. 20",
        "title": "Scenario 6: Count Data, Overdispersion, Hurdle & Zero-Inflated",
        "intro": "Model count outcomes with Poisson and Negative Binomial (NB2) regression, test for overdispersion, handle excess zeros via hurdle or zero-inflated mixtures, and forecast discrete count probabilities.",
        "blocks": [
            (
                "Poisson, NB2 & Overdispersion Score Tests",
                "Include exposure/offsets, test for NB1/NB2 overdispersion, and compute pointwise mean intervals or future-count intervals:",
                """poisson visits offer skill, exposure(days) cluster(worker)
estat overdispersion
predict mu_hat, mu interval

nbreg visits offer skill, exposure(days) cluster(worker)
predict prob0, pr(0)""",
            ),
            (
                "Hurdle & Zero-Inflated Models",
                "Separate participation from positive counts with <code>hurdle</code>, or model structural zeros with <code>zip</code> / <code>zinb</code>:",
                """hurdle visits offer skill, dist(nb2) inflate(offer skill)
zinb visits offer skill, inflate(offer skill)""",
            ),
        ],
    },
    {
        "id": "scenario-selection",
        "nav": "7. Tobit & Selection",
        "badge": "MMA Ch. 16",
        "title": "Scenario 7: Censored, Truncated & Sample Selection Models",
        "intro": "Handle corner-solution and censored outcomes with one-limit or two-limit Tobit, truncated regression, censored median regression (CLAD), and Heckman sample selection.",
        "blocks": [
            (
                "One- & Two-Limit Tobit and CLAD",
                "Specify lower and/or upper censoring bounds with <code>ll()</code> and <code>ul()</code>, or fit distribution-free censored least absolute deviations:",
                """tobit spending age income, ll(0) ul(5000)
estat margins
predict y_cens, ystar(0, 5000)

clad spending income, ll(0) seed(42) reps(199)""",
            ),
            (
                "Heckman Selection (Joint ML & Two-Step)",
                "Estimate joint Gaussian ML or explicit two-step Heckman models with corrected standard errors and original-scale conditional/unconditional expectations:",
                """heckman log_spend age income, select(any_spend = age income site)
predict e_cond, expcond
predict e_all, expall

heckman log_spend age income, select(any_spend = age income site) twostep""",
            ),
        ],
    },
    {
        "id": "scenario-survival",
        "nav": "8. Survival Analysis",
        "badge": "MMA Ch. 17–19",
        "title": "Scenario 8: Survival & Duration Analysis",
        "intro": "Declare duration, failure, and delayed-entry structure with <code>stset</code>, plot Kaplan–Meier and Nelson–Aalen curves with risk tables, fit Cox PH and parametric frailty models, and estimate competing-risk cumulative incidence.",
        "blocks": [
            (
                "Setup, Nonparametric Curves & Log-Rank Tests",
                "Declare survival times, summarize incidence rates and quartiles, plot survival curves by group, and run log-rank tests:",
                """use duration.csv
stset spell, fail(censor1=1)
stdescribe
stsum, by(ui)
sts graph, gwood by(ui) saving("survival_ui.svg") noopen
sts test ui, strata(female)""",
            ),
            (
                "Cox PH, Parametric Frailty & Competing Risks",
                "Fit Cox proportional hazards (Breslow, Efron, or exact discrete likelihood), check PH assumptions with <code>estat phtest</code>, fit Weibull/exponential models with frailty, or compute Aalen–Johansen competing-risk CIFs:",
                """stcox ui age tenure, efron strata(female)
estat phtest, detail

streg ui age tenure, dist(weibull) frailty(gamma) hr
stcif spell, fail(exit_type)""",
            ),
        ],
    },
    {
        "id": "scenario-causal-svy",
        "nav": "9. Causal & Survey",
        "badge": "MMA Ch. 24–25",
        "title": "Scenario 9: Causal Inference & Complex Survey Designs",
        "intro": "Estimate treatment effects using difference-in-differences, doubly robust DiD, propensity-score matching, and double/debiased machine learning, or account for stratified, clustered, probability-weighted survey designs.",
        "blocks": [
            (
                "Difference-in-Differences, Matching & DML",
                "Run two-way panel DiD, two-period doubly robust DiD, propensity-score balance/matching with Abadie–Imbens variance, and cross-fitted Lasso DML:",
                """did outcome treat post, id(unit) time(period)
estat did

drdid outcome, ivar(unit) time(period) treatment(treat) covariates(x1 x2) aipw
psbalance treat x1 x2, pscore(ps)
psmatch outcome, treatment(treat) pscore(ps) neighbor(1) ai
dml outcome treat, controls(x1 x2 x3) folds(5) seed(42)""",
            ),
            (
                "Complex Survey Designs (svyset & svy:)",
                "Register probability weights, strata, PSUs, and finite-population corrections (<code>fpc</code>), then run Taylor-linearized survey estimators and subpopulation analyses:",
                """svyset psu [pweight=wt], strata(strata) fpc(fpc_n)
svy: regress bp age bmi
svy, subpop(female): logit diabetes age bmi""",
            ),
        ],
    },
    {
        "id": "scenario-bayes-mi",
        "nav": "10. Bayesian, MI & ML",
        "badge": "MMA Ch. 12–13, 27",
        "title": "Scenario 10: Bayesian MCMC, Multiple Imputation & Regularization",
        "intro": "Run Gibbs/MCMC posterior simulation for linear, logit, and SUR models with trace/ACF diagnostic plots, impute missing data with Rubin/Barnard–Rubin pooling, or fit cross-validated Lasso/Ridge/Elastic Net.",
        "blocks": [
            (
                "Bayesian Regression, SUR & Chain Diagnostics",
                "Prefix <code>regress</code>, <code>logit</code>, or <code>sureg</code> with <code>bayes:</code>, inspect posterior summaries, and export SVG trace/density/autocorrelation panels:",
                """bayes, mcmcsize(2000) burnin(500) rseed(42): regress logpay training skill
estat bayes
bayesplot, saving("mcmc_diag.svg") noopen""",
            ),
            (
                "Multiple Imputation & Regularized Regression",
                "Perform joint-normal data augmentation, pool OLS or logit estimates via Rubin or Barnard–Rubin rules, or tune penalized regressions via cross-validation:",
                """mi impute mvn y x1 x2, add(10) rseed(123)
mi estimate, barnard: regress y x1 x2

cvlasso y x1 x2 x3 x4, folds(5) seed(42)
postlasso y x1 x2 x3 x4""",
            ),
        ],
    },
]


def build() -> None:
    topics = load_commands()

    if OUT.exists():
        shutil.rmtree(OUT)
    OUT.mkdir(parents=True, exist_ok=True)
    (OUT / ".nojekyll").write_text("")

    # Copy PNG screenshots so docs/manual/ is self-contained for gh-pages
    img_src = ROOT / "docs" / "assets" / "images"
    img_dst = OUT / "assets" / "images"
    if img_src.exists():
        shutil.copytree(img_src, img_dst, dirs_exist_ok=True)

    # Build scenario HTML
    scenario_nav_html = []
    scenario_sections_html = []
    for sc in SCENARIOS:
        scenario_nav_html.append(
            f'<a class="nav-link" href="#{sc["id"]}">'
            f'<span>{html.escape(sc["nav"])}</span>'
            f'<span class="badge">{html.escape(sc["badge"])}</span></a>'
        )
        blocks_html = []
        for b_title, b_desc, b_code in sc["blocks"]:
            blocks_html.append(
                f"""<div class="block">
  <h3>{html.escape(b_title)}</h3>
  <p>{b_desc}</p>
  <div class="code-wrap">
    <button class="copy-btn" type="button" onclick="copyCode(this)">Copy</button>
    <pre><code>{html.escape(b_code)}</code></pre>
  </div>
</div>"""
            )
        extra_media = ""
        if sc["id"] == "getting-started":
            extra_media = """<div class="gallery">
  <figure>
    <img src="assets/images/terminal-session.png" alt="Interactive TabDat session">
    <figcaption>Interactive session comparing OLS and 2SLS on <code>workers.csv</code>.</figcaption>
  </figure>
</div>"""
        elif sc["id"] == "scenario-ols-iv":
            extra_media = """<div class="gallery">
  <figure>
    <img src="assets/images/ols-vs-iv-chart.png" alt="OLS vs 2SLS chart">
    <figcaption>Native SVG comparison of OLS and 2SLS fitted log hourly pay.</figcaption>
  </figure>
</div>"""
        elif sc["id"] == "scenario-qreg":
            extra_media = """<div class="gallery">
  <figure>
    <img src="assets/images/quantile-slope-chart.png" alt="Quantile slope chart">
    <figcaption><code>qregplot</code> slope profile with 95% bootstrap bands and OLS reference.</figcaption>
  </figure>
</div>"""

        scenario_sections_html.append(
            f"""<section id="{sc["id"]}" class="manual-section">
  <div class="section-header">
    <span class="pill">{html.escape(sc["badge"])}</span>
    <h2>{html.escape(sc["title"])}</h2>
  </div>
  <p class="lead">{sc["intro"]}</p>
  {extra_media}
  {''.join(blocks_html)}
</section>"""
        )

    # Build command reference HTML
    assigned = set()
    cat_nav_html = []
    cmd_groups_html = []
    for cat_name, cmd_list in CATEGORIES:
        cat_id = "cat-" + "".join(ch if ch.isalnum() else "-" for ch in cat_name.lower()).strip("-")
        present = [c for c in cmd_list if c in topics]
        assigned.update(present)
        if not present:
            continue
        cat_nav_html.append(f'<a class="nav-link" href="#{cat_id}">{html.escape(cat_name)} <span class="count">{len(present)}</span></a>')
        cards = []
        for cmd in present:
            body = md_to_simple_html(topics[cmd])
            parser_note = ""
            if cmd == "spregress":
                parser_note = '<span class="warn-pill">Parser-only</span>'
            cards.append(
                f"""<article class="cmd-card" data-cmd="{html.escape(cmd)}">
  <header class="cmd-head">
    <code class="cmd-name">{html.escape(cmd)}</code>
    {parser_note}
  </header>
  <div class="cmd-body">{body}</div>
</article>"""
            )
        cmd_groups_html.append(
            f"""<section id="{cat_id}" class="cmd-group">
  <h3>{html.escape(cat_name)}</h3>
  <div class="cmd-grid">{''.join(cards)}</div>
</section>"""
        )

    # Catch any remaining commands not explicitly categorized
    remaining = sorted(set(topics.keys()) - assigned)
    if remaining:
        cat_nav_html.append(f'<a class="nav-link" href="#cat-other">Other Commands <span class="count">{len(remaining)}</span></a>')
        cards = [
            f"""<article class="cmd-card" data-cmd="{html.escape(cmd)}">
  <header class="cmd-head"><code class="cmd-name">{html.escape(cmd)}</code></header>
  <div class="cmd-body">{md_to_simple_html(topics[cmd])}</div>
</article>"""
            for cmd in remaining
        ]
        cmd_groups_html.append(
            f"""<section id="cat-other" class="cmd-group">
  <h3>Other Commands</h3>
  <div class="cmd-grid">{''.join(cards)}</div>
</section>"""
        )

    index_html = f"""<!DOCTYPE html>
<html lang="en" data-theme="light">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>TabDat Explore Rust — User Manual &amp; Command Reference (v{html.escape(VERSION)})</title>
  <link rel="stylesheet" href="styles.css">
</head>
<body>
  <header class="topbar">
    <div class="topbar-left">
      <button class="menu-btn" type="button" onclick="toggleSidebar()" aria-label="Toggle navigation">&#9776;</button>
      <a class="brand" href="#getting-started">TabDat Explore Rust <span class="ver">v{html.escape(VERSION)}</span></a>
    </div>
    <div class="topbar-right">
      <input id="searchInput" type="search" placeholder="Search commands or scenarios (e.g. ivregress, xtreg, stcox)..." oninput="filterDocs(this.value)">
      <button class="theme-btn" type="button" onclick="toggleTheme()" title="Toggle dark/light mode">&#9680;</button>
      <a class="gh-link" href="https://github.com/SaehwanPark/tabdat-explore-rs" target="_blank" rel="noopener">GitHub</a>
    </div>
  </header>

  <div class="layout">
    <aside id="sidebar" class="sidebar">
      <div class="nav-group">
        <div class="nav-title">User Manual (Scenarios)</div>
        {''.join(scenario_nav_html)}
      </div>
      <div class="nav-group">
        <div class="nav-title">Command Reference ({len(topics)})</div>
        {''.join(cat_nav_html)}
      </div>
    </aside>

    <main class="content">
      <div class="hero">
        <h1>TabDat Explore Rust User Manual</h1>
        <p>A practical, scenario-driven guide to exploratory data analysis and graduate microeconometrics in TabDat (aligned with Cameron &amp; Trivedi, <em>Microeconometrics: Methods and Applications</em>), plus the complete command reference.</p>
        <div class="hero-links">
          <a class="btn primary" href="#getting-started">Get Started</a>
          <a class="btn" href="#command-reference">Browse {len(topics)} Commands</a>
          <a class="btn" href="https://github.com/SaehwanPark/tabdat-explore-rs/blob/main/docs/reference/statistical-features.md" target="_blank" rel="noopener">Statistical Feature Matrix</a>
        </div>
      </div>

      {''.join(scenario_sections_html)}

      <section id="command-reference" class="manual-section">
        <div class="section-header">
          <span class="pill">Reference</span>
          <h2>Command Reference ({len(topics)} Commands)</h2>
        </div>
        <p class="lead">Extracted directly from <code>tabdat-explore-rs --help-topic</code> (v{html.escape(VERSION)}). Use the search box at the top to filter by command name or keyword. Note: <code>spregress</code> is currently parser-only.</p>
        {''.join(cmd_groups_html)}
      </section>
    </main>
  </div>

  <script src="app.js"></script>
</body>
</html>
"""

    css = """:root {
  --bg: #ffffff;
  --bg-soft: #f6f8fa;
  --bg-code: #f1f4f8;
  --text: #1f2328;
  --text-muted: #59636e;
  --border: #d0d7de;
  --accent: #0969da;
  --accent-soft: #ddf4ff;
  --pill-bg: #eef2ff;
  --pill-text: #1d4ed8;
  --warn-bg: #fff8c5;
  --warn-text: #9a6700;
  --shadow: 0 1px 3px rgba(0,0,0,0.06);
}
[data-theme="dark"] {
  --bg: #0d1117;
  --bg-soft: #161b22;
  --bg-code: #1c2128;
  --text: #e6edf3;
  --text-muted: #8b949e;
  --border: #30363d;
  --accent: #58a6ff;
  --accent-soft: #1f334d;
  --pill-bg: #1c2d4a;
  --pill-text: #79c0ff;
  --warn-bg: #3b2e00;
  --warn-text: #d29922;
  --shadow: 0 1px 3px rgba(0,0,0,0.3);
}
* { box-sizing: border-box; }
html { scroll-behavior: smooth; scroll-padding-top: 72px; }
body {
  margin: 0;
  font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, Helvetica, Arial, sans-serif;
  background: var(--bg);
  color: var(--text);
  line-height: 1.6;
}
.topbar {
  position: sticky;
  top: 0;
  z-index: 50;
  height: 58px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 0 18px;
  background: var(--bg-soft);
  border-bottom: 1px solid var(--border);
  gap: 12px;
}
.topbar-left, .topbar-right { display: flex; align-items: center; gap: 10px; }
.brand { font-weight: 700; font-size: 16px; color: var(--text); text-decoration: none; white-space: nowrap; }
.ver { font-size: 12px; font-weight: 600; padding: 2px 7px; border-radius: 999px; background: var(--accent-soft); color: var(--accent); margin-left: 6px; }
#searchInput {
  width: min(360px, 42vw);
  padding: 7px 12px;
  border-radius: 8px;
  border: 1px solid var(--border);
  background: var(--bg);
  color: var(--text);
  font-size: 14px;
}
.menu-btn, .theme-btn {
  border: 1px solid var(--border);
  background: var(--bg);
  color: var(--text);
  border-radius: 8px;
  padding: 6px 10px;
  cursor: pointer;
  font-size: 15px;
}
.menu-btn { display: none; }
.gh-link { color: var(--accent); text-decoration: none; font-weight: 600; font-size: 14px; }
.layout { display: flex; max-width: 1440px; margin: 0 auto; }
.sidebar {
  width: 280px;
  flex-shrink: 0;
  position: sticky;
  top: 58px;
  height: calc(100vh - 58px);
  overflow-y: auto;
  padding: 18px 14px;
  border-right: 1px solid var(--border);
  background: var(--bg-soft);
}
.nav-group { margin-bottom: 22px; }
.nav-title { font-size: 11px; font-weight: 700; text-transform: uppercase; letter-spacing: 0.06em; color: var(--text-muted); margin: 0 8px 8px; }
.nav-link {
  display: flex;
  justify-content: space-between;
  align-items: center;
  padding: 6px 10px;
  border-radius: 6px;
  color: var(--text);
  text-decoration: none;
  font-size: 13.5px;
  margin-bottom: 2px;
}
.nav-link:hover { background: var(--accent-soft); color: var(--accent); }
.badge, .count { font-size: 11px; color: var(--text-muted); background: var(--bg); border: 1px solid var(--border); border-radius: 999px; padding: 1px 7px; }
.content { flex: 1; min-width: 0; padding: 32px 40px 80px; max-width: 980px; }
.hero { padding: 28px; border: 1px solid var(--border); border-radius: 12px; background: var(--bg-soft); margin-bottom: 36px; box-shadow: var(--shadow); }
.hero h1 { margin: 0 0 10px; font-size: 28px; }
.hero p { margin: 0 0 18px; color: var(--text-muted); }
.hero-links { display: flex; flex-wrap: wrap; gap: 10px; }
.btn { display: inline-block; padding: 8px 14px; border-radius: 8px; border: 1px solid var(--border); background: var(--bg); color: var(--text); text-decoration: none; font-weight: 600; font-size: 14px; }
.btn.primary { background: var(--accent); color: #fff; border-color: var(--accent); }
.manual-section { margin-bottom: 48px; padding-bottom: 28px; border-bottom: 1px solid var(--border); }
.section-header { display: flex; align-items: center; gap: 10px; flex-wrap: wrap; margin-bottom: 8px; }
.section-header h2 { margin: 0; font-size: 22px; }
.pill { font-size: 12px; font-weight: 600; padding: 2px 9px; border-radius: 999px; background: var(--pill-bg); color: var(--pill-text); }
.warn-pill { font-size: 11px; font-weight: 600; padding: 2px 8px; border-radius: 999px; background: var(--warn-bg); color: var(--warn-text); }
.lead { color: var(--text-muted); margin-top: 4px; }
.block { margin-top: 20px; }
.block h3 { margin: 0 0 6px; font-size: 16px; }
.code-wrap { position: relative; }
pre {
  background: var(--bg-code);
  border: 1px solid var(--border);
  border-radius: 8px;
  padding: 14px 16px;
  overflow-x: auto;
  font-size: 13px;
  line-height: 1.5;
}
code { font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace; font-size: 0.9em; }
.copy-btn {
  position: absolute;
  top: 8px;
  right: 8px;
  font-size: 12px;
  padding: 3px 8px;
  border-radius: 6px;
  border: 1px solid var(--border);
  background: var(--bg);
  color: var(--text-muted);
  cursor: pointer;
}
.copy-btn:hover { color: var(--text); }
.gallery figure { margin: 16px 0; background: var(--bg-soft); border: 1px solid var(--border); border-radius: 10px; padding: 12px; }
.gallery img { max-width: 100%; height: auto; border-radius: 6px; display: block; margin: 0 auto; }
.gallery figcaption { font-size: 13px; color: var(--text-muted); text-align: center; margin-top: 8px; }
.cmd-group { margin-top: 28px; }
.cmd-group h3 { font-size: 18px; margin-bottom: 12px; border-left: 3px solid var(--accent); padding-left: 10px; }
.cmd-grid { display: grid; grid-template-columns: 1fr; gap: 12px; }
.cmd-card { border: 1px solid var(--border); border-radius: 10px; background: var(--bg-soft); padding: 14px 18px; box-shadow: var(--shadow); }
.cmd-head { display: flex; align-items: center; justify-content: space-between; margin-bottom: 8px; }
.cmd-name { font-size: 16px; font-weight: 700; color: var(--accent); }
.cmd-body p { margin: 6px 0; font-size: 14px; }
.cmd-body h5 { margin: 10px 0 4px; font-size: 13px; color: var(--text-muted); }
.hidden { display: none !important; }
@media (max-width: 900px) {
  .menu-btn { display: inline-block; }
  .sidebar { position: fixed; left: -290px; top: 58px; z-index: 60; transition: left 0.2s ease; }
  .sidebar.open { left: 0; }
  .content { padding: 20px 18px 60px; }
}
"""

    js = """function toggleTheme() {
  const root = document.documentElement;
  const next = root.getAttribute('data-theme') === 'dark' ? 'light' : 'dark';
  root.setAttribute('data-theme', next);
  localStorage.setItem('tabdat-theme', next);
}
(function initTheme() {
  const saved = localStorage.getItem('tabdat-theme');
  if (saved) document.documentElement.setAttribute('data-theme', saved);
})();

function toggleSidebar() {
  document.getElementById('sidebar').classList.toggle('open');
}

function copyCode(btn) {
  const code = btn.nextElementSibling.innerText;
  navigator.clipboard.writeText(code).then(() => {
    btn.textContent = 'Copied!';
    setTimeout(() => { btn.textContent = 'Copy'; }, 1400);
  });
}

function filterDocs(q) {
  const query = q.trim().toLowerCase();
  const cards = document.querySelectorAll('.cmd-card');
  const groups = document.querySelectorAll('.cmd-group');
  const sections = document.querySelectorAll('.manual-section:not(#command-reference)');

  if (!query) {
    cards.forEach(c => c.classList.remove('hidden'));
    groups.forEach(g => g.classList.remove('hidden'));
    sections.forEach(s => s.classList.remove('hidden'));
    return;
  }

  sections.forEach(s => {
    const match = s.innerText.toLowerCase().includes(query);
    s.classList.toggle('hidden', !match);
  });

  groups.forEach(g => {
    let anyVisible = false;
    g.querySelectorAll('.cmd-card').forEach(c => {
      const name = c.dataset.cmd.toLowerCase();
      const text = c.innerText.toLowerCase();
      const match = name.includes(query) || text.includes(query);
      c.classList.toggle('hidden', !match);
      if (match) anyVisible = true;
    });
    g.classList.toggle('hidden', !anyVisible);
  });
}
"""

    index_html = "\n".join(line.rstrip() for line in index_html.splitlines()) + "\n"
    (OUT / "index.html").write_text(index_html)
    (OUT / "styles.css").write_text(css)
    (OUT / "app.js").write_text(js)
    print(f"Generated user manual in {OUT} ({len(topics)} commands, {len(SCENARIOS)} scenarios)")


if __name__ == "__main__":
    build()

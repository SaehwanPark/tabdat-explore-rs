//! Canonical command catalogs, schemas, effects, and serialization envelopes.

use crate::help::{available_help_topics, load_help_topic_text};

pub const COMMAND_NAMES: &[&str] = &[
  "append",
  "assert",
  "bar",
  "bayes",
  "bayesplot",
  "bootstrap",
  "by",
  "cfregress",
  "clad",
  "clogit",
  "codebook",
  "collapse",
  "condition",
  "corr",
  "correlate",
  "count",
  "cvelasticnet",
  "cvlasso",
  "cvridge",
  "datasignature",
  "decode",
  "describe",
  "did",
  "dml",
  "doctor",
  "drdid",
  "drop",
  "duplicates",
  "eivlogit",
  "elasticnet",
  "encode",
  "estat",
  "estimates",
  "exit",
  "export",
  "fracreg",
  "generate",
  "gsort",
  "head",
  "heckman",
  "help",
  "hettest",
  "histogram",
  "hurdle",
  "isid",
  "ivprobit",
  "ivregress",
  "join",
  "keep",
  "label",
  "lasso",
  "lincom",
  "line",
  "logit",
  "lowess",
  "lpoly",
  "maxscore",
  "mi",
  "missing",
  "mkspline",
  "mlogit",
  "nbreg",
  "nl",
  "nlogit",
  "ologit",
  "panel",
  "poisson",
  "postlasso",
  "predict",
  "probit",
  "psbalance",
  "psmatch",
  "qreg",
  "qregplot",
  "quit",
  "recode",
  "reg3",
  "regress",
  "rename",
  "replace",
  "reshape",
  "ridge",
  "run",
  "save",
  "scatter",
  "select",
  "set",
  "sktest",
  "sort",
  "spregress",
  "sql",
  "sqreg",
  "status",
  "stcif",
  "stcox",
  "stdes",
  "stdescribe",
  "streg",
  "sts",
  "stset",
  "stsum",
  "summarize",
  "sureg",
  "svy",
  "svyset",
  "tabulate",
  "tail",
  "test",
  "tobit",
  "truncreg",
  "ttest",
  "use",
  "xtabond",
  "xtdata",
  "xtdes",
  "xtdescribe",
  "xtgee",
  "xtlogit",
  "xtpoisson",
  "xtreg",
  "xtsum",
  "zinb",
  "zip",
];

pub use tabdat_domain::*;

pub fn command_catalog_result() -> CommandCatalogResult {
  let help_topics = available_help_topics();
  let commands = COMMAND_NAMES
    .iter()
    .map(|&name| CommandCatalogEntry {
      help_topic: if help_topics.contains(&name) {
        Some(name.to_string())
      } else {
        None
      },
      name: name.to_string(),
    })
    .collect();
  CommandCatalogResult { commands }
}

pub fn command_effect_catalog_result() -> CommandEffectCatalogResult {
  let commands = vec![
    CommandEffectEntry {
      effects: vec![CommandEffect::Read, CommandEffect::Write],
      name: "append".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read],
      name: "assert".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read, CommandEffect::Plot],
      name: "bar".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read],
      name: "bayes".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read, CommandEffect::Plot],
      name: "bayesplot".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read, CommandEffect::Write],
      name: "bootstrap".to_string(),
    },
    CommandEffectEntry {
      effects: vec![
        CommandEffect::Read,
        CommandEffect::Write,
        CommandEffect::Control,
        CommandEffect::Plot,
      ],
      name: "by".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read],
      name: "cfregress".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read],
      name: "clad".into(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read],
      name: "clogit".into(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read],
      name: "codebook".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read, CommandEffect::Write],
      name: "collapse".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read],
      name: "condition".into(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read],
      name: "corr".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read],
      name: "correlate".into(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read],
      name: "count".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read, CommandEffect::Write],
      name: "cvelasticnet".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read, CommandEffect::Write],
      name: "cvlasso".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read, CommandEffect::Write],
      name: "cvridge".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read],
      name: "datasignature".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read, CommandEffect::Write],
      name: "decode".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read],
      name: "describe".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read],
      name: "did".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read],
      name: "dml".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read],
      name: "doctor".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read],
      name: "drdid".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read, CommandEffect::Write],
      name: "drop".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read],
      name: "duplicates".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read],
      name: "eivlogit".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read],
      name: "elasticnet".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read, CommandEffect::Write],
      name: "encode".to_string(),
    },
    CommandEffectEntry {
      effects: vec![
        CommandEffect::Read,
        CommandEffect::Write,
        CommandEffect::Plot,
      ],
      name: "estat".to_string(),
    },
    CommandEffectEntry {
      effects: vec![
        CommandEffect::Read,
        CommandEffect::Write,
        CommandEffect::Control,
      ],
      name: "estimates".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Control],
      name: "exit".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read, CommandEffect::Write],
      name: "export".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read],
      name: "fracreg".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read, CommandEffect::Write],
      name: "generate".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read, CommandEffect::Write],
      name: "gsort".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read],
      name: "head".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read],
      name: "heckman".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Control],
      name: "help".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read],
      name: "hettest".into(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read, CommandEffect::Plot],
      name: "histogram".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read],
      name: "hurdle".into(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read],
      name: "isid".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read],
      name: "ivprobit".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read],
      name: "ivregress".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read, CommandEffect::Write],
      name: "join".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read, CommandEffect::Write],
      name: "keep".to_string(),
    },
    CommandEffectEntry {
      effects: vec![
        CommandEffect::Read,
        CommandEffect::Write,
        CommandEffect::Control,
      ],
      name: "label".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read],
      name: "lasso".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read],
      name: "lincom".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read, CommandEffect::Plot],
      name: "line".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read],
      name: "logit".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read, CommandEffect::Write],
      name: "lowess".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read, CommandEffect::Write],
      name: "lpoly".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read],
      name: "maxscore".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read, CommandEffect::Write],
      name: "mi".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read],
      name: "missing".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read, CommandEffect::Write],
      name: "mkspline".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read],
      name: "mlogit".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read],
      name: "nbreg".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read],
      name: "nl".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read],
      name: "nlogit".into(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read],
      name: "ologit".into(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Control],
      name: "panel".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read],
      name: "poisson".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read],
      name: "postlasso".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read, CommandEffect::Write],
      name: "predict".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read],
      name: "probit".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read],
      name: "psbalance".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read],
      name: "psmatch".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read],
      name: "qreg".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read, CommandEffect::Plot],
      name: "qregplot".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Control],
      name: "quit".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read, CommandEffect::Write],
      name: "recode".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read],
      name: "reg3".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read],
      name: "regress".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read, CommandEffect::Write],
      name: "rename".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read, CommandEffect::Write],
      name: "replace".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read, CommandEffect::Write],
      name: "reshape".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read],
      name: "ridge".to_string(),
    },
    CommandEffectEntry {
      effects: vec![
        CommandEffect::Read,
        CommandEffect::Write,
        CommandEffect::Control,
        CommandEffect::Plot,
      ],
      name: "run".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read, CommandEffect::Write],
      name: "save".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read, CommandEffect::Plot],
      name: "scatter".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read, CommandEffect::Write],
      name: "select".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Control],
      name: "set".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read],
      name: "sktest".into(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read, CommandEffect::Write],
      name: "sort".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read],
      name: "spregress".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read, CommandEffect::Write],
      name: "sql".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read],
      name: "sqreg".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read],
      name: "status".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read],
      name: "stcif".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read],
      name: "stcox".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read],
      name: "stdes".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read],
      name: "stdescribe".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read],
      name: "streg".to_string(),
    },
    CommandEffectEntry {
      effects: vec![
        CommandEffect::Read,
        CommandEffect::Write,
        CommandEffect::Plot,
      ],
      name: "sts".into(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read, CommandEffect::Control],
      name: "stset".into(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read],
      name: "stsum".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read],
      name: "summarize".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read],
      name: "sureg".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read],
      name: "svy".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read, CommandEffect::Control],
      name: "svyset".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read],
      name: "tabulate".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read],
      name: "tail".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read],
      name: "test".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read],
      name: "tobit".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read],
      name: "truncreg".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read],
      name: "ttest".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read, CommandEffect::Control],
      name: "use".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read],
      name: "xtabond".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read, CommandEffect::Write],
      name: "xtdata".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read],
      name: "xtdes".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read],
      name: "xtdescribe".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read],
      name: "xtgee".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read],
      name: "xtlogit".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read],
      name: "xtpoisson".into(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read],
      name: "xtreg".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read],
      name: "xtsum".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read],
      name: "zinb".to_string(),
    },
    CommandEffectEntry {
      effects: vec![CommandEffect::Read],
      name: "zip".to_string(),
    },
  ];
  CommandEffectCatalogResult { commands }
}

pub fn describe_command_result(name: &str) -> Result<CommandSchemaResult, String> {
  let normalized = name.trim().to_ascii_lowercase();
  if normalized.is_empty() {
    return Err("command name cannot be empty".to_string());
  }
  if !COMMAND_NAMES.contains(&normalized.as_str()) {
    return Err(format!("unknown command name: {normalized}"));
  }
  let help_topics = available_help_topics();
  let help_topic = if help_topics.contains(&normalized.as_str()) {
    Some(normalized.clone())
  } else {
    None
  };
  get_command_schema(&normalized, help_topic)
}

fn get_command_schema(
  name: &str,
  help_topic: Option<String>,
) -> Result<CommandSchemaResult, String> {
  match name {
    "append" => Ok(CommandSchemaResult {
      arguments: vec![ArgumentDescriptor {
        name: "table".to_string(),
        required: true,
      }],
      help_topic,
      name: "append".to_string(),
      options: vec![],
      syntax: "append tablename".to_string(),
    }),
    "assert" => Ok(CommandSchemaResult {
      arguments: vec![ArgumentDescriptor {
        name: "expression".to_string(),
        required: true,
      }],
      help_topic,
      name: "assert".to_string(),
      options: vec![],
      syntax: "assert <boolean-expression>".to_string(),
    }),
    "bar" => Ok(CommandSchemaResult {
      arguments: vec![ArgumentDescriptor {
        name: "variable".to_string(),
        required: true,
      }],
      help_topic,
      name: "bar".to_string(),
      options: vec![
        OptionDescriptor {name:"missing".into(),required:false},
        OptionDescriptor {name:"saving".into(),required:true},
        OptionDescriptor {name:"noopen".into(),required:true},
      ],
      syntax: "bar varname, [missing] saving(path.svg) noopen".into(),
    }),
    "bayes" => Ok(CommandSchemaResult {
      arguments: vec![
        ArgumentDescriptor {
          name: "model".to_string(),
          required: true,
        },
        ArgumentDescriptor {
          name: "depvar".to_string(),
          required: true,
        },
        ArgumentDescriptor {
          name: "indepvars".to_string(),
          required: true,
        },
      ],
      help_topic,
      name: "bayes".to_string(),
      options: vec![
        OptionDescriptor {
          name: "n_iter".to_string(),
          required: false,
        },
        OptionDescriptor {
          name: "tol".to_string(),
          required: false,
        },
        OptionDescriptor {
          name: "noconstant".to_string(),
          required: false,
        },
        OptionDescriptor { name: "draws".to_string(), required: false },
        OptionDescriptor { name: "burnin".to_string(), required: false },
        OptionDescriptor { name: "tune".to_string(), required: false },
        OptionDescriptor { name: "chains".to_string(), required: false },
        OptionDescriptor { name: "thin".to_string(), required: false },
        OptionDescriptor { name: "seed".to_string(), required: false },
        OptionDescriptor { name: "rseed".to_string(), required: false },
        OptionDescriptor { name: "prior".to_string(), required: false },
      ],
      syntax: "bayes linear y xvars [, n_iter(300) tol(0.001) noconstant] | bayes [, draws(1000) burnin(1000) chains(4) thin(1) seed(0) prior(name,dist)]: regress y xvars [, noconstant] | bayes [, options]: logit y xvars [, noconstant] | bayes [, options]: sureg (y1 x1) (y2 x2)".to_string(),
    }),
    "bayesplot" => Ok(CommandSchemaResult {
      arguments: vec![ArgumentDescriptor {
        name: "subcommand".to_string(),
        required: true,
      }],
      help_topic,
      name: "bayesplot".to_string(),
      options: vec![
        OptionDescriptor {name:"saving".into(),required:true},
        OptionDescriptor {name:"noopen".into(),required:true},
      ],
      syntax: "bayesplot trace|density|autocorrelation, saving(path.svg) noopen".to_string(),
    }),
    "bootstrap" => Ok(CommandSchemaResult {
      name:"bootstrap".to_owned(),help_topic,
      arguments:vec![ArgumentDescriptor { name:"y".into(),required:true },ArgumentDescriptor { name:"xvars".into(),required:true }],
      options:vec![OptionDescriptor { name:"seed".into(),required:true },OptionDescriptor { name:"reps".into(),required:false },OptionDescriptor { name:"noconstant".into(),required:false },OptionDescriptor { name:"cluster".into(),required:false },OptionDescriptor { name:"coefdraws".into(),required:false },OptionDescriptor { name:"quantiles".into(),required:false },OptionDescriptor { name:"contrast".into(),required:false },OptionDescriptor { name:"model".into(),required:false },OptionDescriptor { name:"time".into(),required:false },OptionDescriptor { name:"diagnose".into(),required:false },OptionDescriptor { name:"nearest".into(),required:false },OptionDescriptor { name:"radii".into(),required:false },OptionDescriptor { name:"kernel".into(),required:false },OptionDescriptor { name:"strata".into(),required:false },OptionDescriptor { name:"alpha".into(),required:false },OptionDescriptor { name:"comsup".into(),required:false }],
      syntax:"bootstrap y xvars, seed(integer) [reps(200) noconstant] [cluster(unit)] [quantiles(values) [contrast(variable)]] [coefdraws(table)] | model(gaussian_pooled_pivot_gee) diagnose cluster(unit) time(period) seed(integer) [reps(200)] | model(gaussian_ar1_gee) cluster(unit) time(period) seed(integer) [reps(200)] [coefdraws(table)] | model(gaussian_exchangeable_gee) cluster(unit) seed(integer) [reps(200)] [coefdraws(table)] | bootstrap y treatment xvars, model(psmatch) seed(integer) [reps(200)] [nearest] [radii(values)] [kernel(#)] [strata(#) [alpha(#)]] [comsup]".into(),
    }),
    "by" => Ok(CommandSchemaResult {
      arguments: vec![
        ArgumentDescriptor {
          name: "variables".to_string(),
          required: true,
        },
        ArgumentDescriptor {
          name: "command".to_string(),
          required: true,
        },
      ],
      help_topic,
      name: "by".to_string(),
      options: vec![],
      syntax: "by varlist: command".to_string(),
    }),
    "cfregress" => Ok(CommandSchemaResult {
      arguments: vec![
        ArgumentDescriptor {
          name: "depvar".to_string(),
          required: true,
        },
        ArgumentDescriptor {
          name: "indepvars".to_string(),
          required: false,
        },
      ],
      help_topic,
      name: "cfregress".to_string(),
      options: vec![
        OptionDescriptor {
          name: "endog".to_string(),
          required: true,
        },
        OptionDescriptor {
          name: "iv".to_string(),
          required: true,
        },
        OptionDescriptor {name:"robust".into(),required:false},
        OptionDescriptor {name:"cluster".into(),required:false},
        OptionDescriptor {name:"noconstant".into(),required:false},
      ],
      syntax: "cfregress y [exog...], endog(x) iv(z...) [robust|cluster(var)] [noconstant]".into(),
    }),
    "codebook" => Ok(CommandSchemaResult {
      arguments: vec![ArgumentDescriptor {
        name: "variables".to_string(),
        required: false,
      }],
      help_topic,
      name: "codebook".to_string(),
      options: vec![],
      syntax: "codebook [varlist]".to_string(),
    }),
    "collapse" => Ok(CommandSchemaResult {
      arguments: vec![ArgumentDescriptor {
        name: "targets".to_string(),
        required: true,
      }],
      help_topic,
      name: "collapse".to_string(),
      options: vec![OptionDescriptor {
        name: "by".to_string(),
        required: false,
      }],
      syntax: "collapse (stat) vars [, by(vars)]".to_string(),
    }),
    "condition"=>Ok(CommandSchemaResult{
      arguments:vec![ArgumentDescriptor{name:"variables".into(),required:true}],
      help_topic,
      name:name.to_owned(),
      options:vec![OptionDescriptor{name:"noconstant".into(),required:false}],
      syntax:"condition varlist [if expr] [, noconstant]".into(),
    }),
    "corr" | "correlate" => Ok(CommandSchemaResult {
      arguments: vec![ArgumentDescriptor {
        name: "variables".into(),
        required: true,
      }],
      help_topic,
      name: name.to_owned(),
      options: vec![OptionDescriptor {
        name: "covariance".into(),
        required: false,
      }],
      syntax: format!("{name} varlist [if expr] [, covariance]"),
    }),
    "count" => Ok(CommandSchemaResult {
      arguments: vec![],
      help_topic,
      name: "count".to_string(),
      options: vec![],
      syntax: "count [if expr]".to_string(),
    }),
    "cvelasticnet" => Ok(CommandSchemaResult {
      arguments: vec![
        ArgumentDescriptor {
          name: "model".to_string(),
          required: true,
        },
        ArgumentDescriptor {
          name: "depvar".to_string(),
          required: true,
        },
        ArgumentDescriptor {
          name: "indepvars".to_string(),
          required: true,
        },
      ],
      help_topic,
      name: "cvelasticnet".to_string(),
      options: vec![
        OptionDescriptor {
          name: "cv".to_string(),
          required: false,
        },
        OptionDescriptor {
          name: "l1_ratio".to_string(),
          required: false,
        },
        OptionDescriptor {
          name: "noconstant".to_string(),
          required: false,
        },
      ],
      syntax: "cvelasticnet linear y x1 x2 [, cv(k) l1_ratio(r1 r2 ...) noconstant]".to_string(),
    }),
    "cvlasso" => Ok(CommandSchemaResult {
      arguments: vec![
        ArgumentDescriptor {
          name: "model".to_string(),
          required: true,
        },
        ArgumentDescriptor {
          name: "depvar".to_string(),
          required: true,
        },
        ArgumentDescriptor {
          name: "indepvars".to_string(),
          required: true,
        },
      ],
      help_topic,
      name: "cvlasso".to_string(),
      options: vec![
        OptionDescriptor {
          name: "cv".to_string(),
          required: false,
        },
        OptionDescriptor {
          name: "noconstant".to_string(),
          required: false,
        },
      ],
      syntax: "cvlasso linear y x1 x2 [, cv(k) noconstant]".to_string(),
    }),
    "cvridge" => Ok(CommandSchemaResult {
      arguments: vec![
        ArgumentDescriptor {
          name: "model".to_string(),
          required: true,
        },
        ArgumentDescriptor {
          name: "depvar".to_string(),
          required: true,
        },
        ArgumentDescriptor {
          name: "indepvars".to_string(),
          required: true,
        },
      ],
      help_topic,
      name: "cvridge".to_string(),
      options: vec![
        OptionDescriptor {
          name: "cv".to_string(),
          required: false,
        },
        OptionDescriptor {
          name: "noconstant".to_string(),
          required: false,
        },
      ],
      syntax: "cvridge linear y x1 x2 [, cv(k) noconstant]".to_string(),
    }),
    "datasignature" => Ok(CommandSchemaResult {
      arguments: vec![],
      help_topic,
      name: "datasignature".to_string(),
      options: vec![],
      syntax: "datasignature".to_string(),
    }),
    "decode" => Ok(CommandSchemaResult {
      arguments: vec![ArgumentDescriptor {
        name: "source".to_string(),
        required: true,
      }],
      help_topic,
      name: "decode".to_string(),
      options: vec![OptionDescriptor {
        name: "generate".to_string(),
        required: true,
      }],
      syntax: "decode numvar, generate(newvar)".to_string(),
    }),
    "describe" => Ok(CommandSchemaResult {
      arguments: vec![],
      help_topic,
      name: "describe".to_string(),
      options: vec![],
      syntax: "describe".to_string(),
    }),
    "did" => Ok(CommandSchemaResult {
      arguments:vec![ArgumentDescriptor{name:"depvar".into(),required:true},ArgumentDescriptor{name:"controls".into(),required:false}],
      help_topic,name:"did".to_string(),
      options:vec![OptionDescriptor{name:"treat".into(),required:true},OptionDescriptor{name:"post".into(),required:true},
        OptionDescriptor{name:"robust".into(),required:false},OptionDescriptor{name:"cluster".into(),required:false}],
      syntax:"did y [controls], treat(var) post(var) [robust | cluster(id)]".into(),
    }),
    "dml" => Ok(CommandSchemaResult {
      arguments: vec![
        ArgumentDescriptor {
          name: "estimator".to_string(),
          required: true,
        },
        ArgumentDescriptor {
          name: "depvar".to_string(),
          required: true,
        },
        ArgumentDescriptor {
          name: "controls".to_string(),
          required: true,
        },
      ],
      help_topic,
      name: "dml".to_string(),
      options: ["treat","folds","alpha","robust","seed","noconstant"].into_iter()
        .map(|name|OptionDescriptor{name:name.into(),required:name=="treat"}).collect(),
      syntax: "dml linear y controls, treat(var) [folds(n) alpha(number) robust seed(n) noconstant]".to_string(),
    }),
    "doctor" => Ok(CommandSchemaResult {
      arguments: vec![],
      help_topic,
      name: "doctor".to_string(),
      options: vec![],
      syntax: "doctor".to_string(),
    }),
    "drdid" => Ok(CommandSchemaResult {
      arguments:vec![ArgumentDescriptor{name:"depvar".into(),required:true},ArgumentDescriptor{name:"covariates".into(),required:false}],
      name:"drdid".into(),help_topic,
      options:["treat","post","method","robust","bootstrap","seed"].into_iter().map(|name|OptionDescriptor{name:name.into(),required:matches!(name,"treat"|"post")}).collect(),
      syntax:"drdid y [covariates], treat(var) post(var) [method(or|ipw|aipw) robust bootstrap(n) seed(n)]".into(),
    }),
    "drop" => Ok(CommandSchemaResult {
      arguments: vec![ArgumentDescriptor {
        name: "variables".to_string(),
        required: true,
      }],
      help_topic,
      name: "drop".to_string(),
      options: vec![],
      syntax: "drop varlist".to_string(),
    }),
    "duplicates" => Ok(CommandSchemaResult {
      arguments: vec![ArgumentDescriptor {
        name: "variables".to_string(),
        required: false,
      }],
      help_topic,
      name: "duplicates".to_string(),
      options: vec![],
      syntax: "duplicates [report] [varlist]".to_string(),
    }),
    "eivlogit" => Ok(CommandSchemaResult{
      arguments:vec![
        ArgumentDescriptor{name:"depvar".into(),required:true},
        ArgumentDescriptor{name:"proxy".into(),required:true},
      ],
      help_topic,
      name:"eivlogit".into(),
      options:vec![
        OptionDescriptor{name:"uniform01".into(),required:true},
        OptionDescriptor{name:"ratio".into(),required:true},
        OptionDescriptor{name:"robust".into(),required:false},
      ],
      syntax:"eivlogit y w, uniform01 ratio(r) [robust]".into(),
    }),
    "elasticnet" => Ok(CommandSchemaResult {
      arguments: vec![
        ArgumentDescriptor {
          name: "model".to_string(),
          required: true,
        },
        ArgumentDescriptor {
          name: "depvar".to_string(),
          required: true,
        },
        ArgumentDescriptor {
          name: "indepvars".to_string(),
          required: true,
        },
      ],
      help_topic,
      name: "elasticnet".to_string(),
      options: vec![
        OptionDescriptor {
          name: "alpha".to_string(),
          required: false,
        },
        OptionDescriptor {
          name: "l1_ratio".to_string(),
          required: false,
        },
        OptionDescriptor {
          name: "noconstant".to_string(),
          required: false,
        },
      ],
      syntax: "elasticnet linear y xvars [, alpha(1) l1_ratio(0.5) noconstant]".to_string(),
    }),
    "encode" => Ok(CommandSchemaResult {
      arguments: vec![ArgumentDescriptor {
        name: "source".to_string(),
        required: true,
      }],
      help_topic,
      name: "encode".to_string(),
      options: vec![
        OptionDescriptor {
          name: "generate".to_string(),
          required: true,
        },
        OptionDescriptor {
          name: "label".to_string(),
          required: false,
        },
      ],
      syntax: "encode strvar, generate(newvar)".to_string(),
    }),
    "estat" => Ok(CommandSchemaResult {
      arguments: vec![ArgumentDescriptor {
        name: "subcommand".to_string(),
        required: true,
      }],
      help_topic,
      name: "estat".to_string(),
      options: vec![
        OptionDescriptor { name: "detail".into(), required:false },
        OptionDescriptor { name: "log".into(), required:false },
        OptionDescriptor { name: "rank".into(), required:false },
        OptionDescriptor { name: "km".into(), required:false },
        OptionDescriptor { name: "coefficient".into(), required:false },
        OptionDescriptor { name: "subset".into(), required:false },
        OptionDescriptor { name: "max".to_string(), required: false },
        OptionDescriptor { name: "ci".to_string(), required: false },
        OptionDescriptor { name: "level".to_string(), required: false },
        OptionDescriptor {
          name: "null".to_string(),
          required: false,
        },
        OptionDescriptor {
          name: "discrete".to_string(),
          required: false,
        },
        OptionDescriptor { name: "atmeans".to_string(), required: false },
        OptionDescriptor { name: "exclude".to_string(), required: false },
        OptionDescriptor {
          name: "factor".to_string(),
          required: false,
        },
        OptionDescriptor {
          name: "saving".to_string(),
          required: false,
        },
        OptionDescriptor {
          name: "noopen".to_string(),
          required: false,
        },
        OptionDescriptor {
          name: "group".to_string(),
          required: false,
        },
        OptionDescriptor {
          name: "nb1".to_string(),
          required: false,
        },
        OptionDescriptor{name:"rhs".into(),required:false},
        OptionDescriptor{name:"iid".into(),required:false},
        OptionDescriptor{name:"fstat".into(),required:false},
        OptionDescriptor{name:"into".into(),required:false},
      ],
      syntax: "estat phtest [, detail] [log | rank | km] | estat bayes | estat did | estat drdid | estat dml | estat vif | estat condition | estat hettest [, rhs iid|fstat] | estat firststage | estat ar, null(b1 b2 ...) | estat ar, ci [coefficient(name)] [level(95)] | estat ar, subset(names) null(values) | estat ar, subset(name) ci [level(95)] | estat overid | estat gmmcompare [, into(TABLE)] | estat abond | estat endogenous | estat margins | estat margins, atmeans | estat margins, discrete(variable) | estat margins, factor(variable) | estat iia, exclude(integer) | estat proportionalodds | estat overdispersion [, nb1] | estat countprob [, max(10)] | estat countgof [, max(10)] | estat gof | estat gof, group(10)".to_string(),
    }),
    "estimates" => Ok(CommandSchemaResult {
      arguments: vec![
        ArgumentDescriptor { name: "action".into(), required: true },
        ArgumentDescriptor { name: "names".into(), required: true },
      ],
      help_topic,
      name: "estimates".into(),
      options: vec![OptionDescriptor { name: "covariance".into(), required: false },OptionDescriptor { name: "criteria".into(), required:false },OptionDescriptor { name: "into".into(), required:false }],
      syntax: "estimates store NAME [, covariance(working|sandwich)] | estimates table NAME [NAME ...] [, criteria | into(TABLE)] | estimates drop NAME [NAME ...]".into(),
    }),
    "exit" => Ok(CommandSchemaResult {
      arguments: vec![],
      help_topic,
      name: "exit".to_string(),
      options: vec![],
      syntax: "exit".to_string(),
    }),
    "export" => Ok(CommandSchemaResult {
      arguments: vec![ArgumentDescriptor {
        name: "filename".to_string(),
        required: true,
      }],
      help_topic,
      name: "export".to_string(),
      options: vec![],
      syntax: "export filename".to_string(),
    }),
    "fracreg" => Ok(CommandSchemaResult {
      arguments: vec![
        ArgumentDescriptor { name: "link".into(), required: true },
        ArgumentDescriptor { name: "depvar".into(), required: true },
        ArgumentDescriptor { name: "indepvars".into(), required: true },
      ],
      help_topic,
      name: "fracreg".into(),
      options: vec![
        OptionDescriptor { name: "robust".into(), required: false },
        OptionDescriptor { name: "cluster".into(), required: false },
        OptionDescriptor { name: "noconstant".into(), required: false },
      ],
      syntax: "fracreg logit|probit share xvars [, robust | cluster(group)] [noconstant]".into(),
    }),
    "generate" => Ok(CommandSchemaResult {
      arguments: vec![
        ArgumentDescriptor {
          name: "variable".to_string(),
          required: true,
        },
        ArgumentDescriptor {
          name: "expression".to_string(),
          required: true,
        },
      ],
      help_topic,
      name: "generate".to_string(),
      options: vec![],
      syntax: "generate newvar = exp".to_string(),
    }),
    "gsort" => Ok(CommandSchemaResult {
      arguments: vec![ArgumentDescriptor {
        name: "keys".to_string(),
        required: true,
      }],
      help_topic,
      name: "gsort".to_string(),
      options: vec![],
      syntax: "gsort [+|-]varlist".to_string(),
    }),
    "head" => Ok(CommandSchemaResult {
      arguments: vec![ArgumentDescriptor {
        name: "n".to_string(),
        required: false,
      }],
      help_topic,
      name: "head".to_string(),
      options: vec![],
      syntax: "head [N]".to_string(),
    }),
    "heckman" => Ok(CommandSchemaResult {
      arguments: vec![
        ArgumentDescriptor {
          name: "depvar".to_string(),
          required: true,
        },
        ArgumentDescriptor {
          name: "indepvars".to_string(),
          required: true,
        },
      ],
      help_topic,
      name: "heckman".to_string(),
      options: vec![
        OptionDescriptor {
          name: "selectdep".to_string(),
          required: true,
        },
        OptionDescriptor {
          name: "select".to_string(),
          required: true,
        },
        OptionDescriptor {
          name: "twostep".to_string(),
          required: false,
        },
        OptionDescriptor {
          name: "noconstant".to_string(),
          required: false,
        },
      ],
      syntax: "heckman y x1 x2, selectdep(var) select(vars) [twostep] [noconstant]".to_string(),
    }),
    "help" => Ok(CommandSchemaResult {
      arguments: vec![ArgumentDescriptor {
        name: "topic".to_string(),
        required: false,
      }],
      help_topic,
      name: "help".to_string(),
      options: vec![],
      syntax: "help [topic]".to_string(),
    }),
    "hettest"=>Ok(CommandSchemaResult{
      arguments:vec![],help_topic,name:name.to_owned(),
      options:["rhs","iid","fstat"].into_iter().map(|name|OptionDescriptor{name:name.into(),required:false}).collect(),
      syntax:"hettest [, rhs iid|fstat]".into(),
    }),
    "histogram" => Ok(CommandSchemaResult {
      arguments: vec![ArgumentDescriptor {
        name: "variable".to_string(),
        required: true,
      }],
      help_topic,
      name: "histogram".to_string(),
      options: vec![
        OptionDescriptor { name: "saving".to_string(), required: true },
        OptionDescriptor { name: "noopen".to_string(), required: true },
        OptionDescriptor { name: "bins".to_string(), required: false },
        OptionDescriptor { name: "density".to_string(), required: false },
        OptionDescriptor { name: "discrete".to_string(), required: false },
        OptionDescriptor { name: "kdensity".to_string(), required: false },
      ],
      syntax: "histogram varname, saving(\"file.svg\") noopen [bins=n | discrete] [density] [kdensity]".to_string(),
    }),
    "hurdle"=>Ok(CommandSchemaResult{
      arguments:vec![
        ArgumentDescriptor{name:"depvar".into(),required:true},
        ArgumentDescriptor{name:"indepvars".into(),required:true},
      ],
      help_topic,name:"hurdle".into(),
      options:vec![
        OptionDescriptor{name:"positive".into(),required:true},
        OptionDescriptor{name:"nb2".into(),required:false},
        OptionDescriptor{name:"robust".into(),required:false},
        OptionDescriptor{name:"cluster".into(),required:false},
        OptionDescriptor{name:"noconstant".into(),required:false},
      ],
      syntax:"hurdle y xvars, positive(zvars) [nb2] [robust | cluster(unit)] [noconstant]".into(),
    }),
    "isid" => Ok(CommandSchemaResult {
      arguments: vec![ArgumentDescriptor {
        name: "variables".to_string(),
        required: true,
      }],
      help_topic,
      name: "isid".to_string(),
      options: vec![OptionDescriptor {
        name: "missok".to_string(),
        required: false,
      }],
      syntax: "isid varlist [, missok]".to_string(),
    }),
    "ivprobit" => Ok(CommandSchemaResult {
      arguments: vec![
        ArgumentDescriptor {name: "depvar".into(), required: true},
        ArgumentDescriptor {name: "indepvars".into(), required: false},
      ],
      help_topic,
      name: "ivprobit".into(),
      options: vec![
        OptionDescriptor { name: "endog".into(), required: true },
        OptionDescriptor { name: "iv".into(), required: true },
        OptionDescriptor { name: "robust".into(), required: false },
        OptionDescriptor { name: "cluster".into(), required: false },
        OptionDescriptor { name: "noconstant".into(), required: false },
      ],
      syntax: "ivprobit y [exog...], endog(x) iv(z) [robust|cluster(var)] [noconstant]".into(),
    }),
    "ivregress" => Ok(CommandSchemaResult {
      arguments: vec![
        ArgumentDescriptor {
          name: "estimator".to_string(),
          required: true,
        },
        ArgumentDescriptor {
          name: "depvar".to_string(),
          required: true,
        },
        ArgumentDescriptor {
          name: "indepvars".to_string(),
          required: false,
        },
      ],
      help_topic,
      name: "ivregress".to_string(),
      options: vec![
        OptionDescriptor {
          name: "endog".to_string(),
          required: true,
        },
        OptionDescriptor {
          name: "iv".to_string(),
          required: true,
        },
        OptionDescriptor {
          name: "robust".to_string(),
          required: false,
        },
        OptionDescriptor {
          name: "cluster".to_string(),
          required: false,
        },
        OptionDescriptor {
          name: "noconstant".to_string(),
          required: false,
        },
      ],
      syntax: "ivregress 2sls y [exog...], endog(endog_vars) iv(excluded_instruments) [robust|cluster(var)|noconstant] | ivregress gmm y [exog...], endog(endog_vars) iv(excluded_instruments) robust|cluster(var) [noconstant]".to_string(),
    }),
    "join" => Ok(CommandSchemaResult {
      arguments: vec![
        ArgumentDescriptor {
          name: "table".to_string(),
          required: true,
        },
        ArgumentDescriptor {
          name: "keys".to_string(),
          required: true,
        },
      ],
      help_topic,
      name: "join".to_string(),
      options: vec![
        OptionDescriptor {
          name: "how".to_string(),
          required: false,
        },
        OptionDescriptor {
          name: "suffix".to_string(),
          required: false,
        },
      ],
      syntax: "join tablename on keys".to_string(),
    }),
    "keep" => Ok(CommandSchemaResult {
      arguments: vec![ArgumentDescriptor {
        name: "variables".to_string(),
        required: true,
      }],
      help_topic,
      name: "keep".to_string(),
      options: vec![],
      syntax: "keep varlist".to_string(),
    }),
    "label" => Ok(CommandSchemaResult {
      arguments: vec![
        ArgumentDescriptor {
          name: "subcommand".to_string(),
          required: true,
        },
        ArgumentDescriptor {
          name: "arguments".to_string(),
          required: false,
        },
      ],
      help_topic,
      name: "label".to_string(),
      options: vec![
        OptionDescriptor {
          name: "clear".to_string(),
          required: false,
        },
        OptionDescriptor {
          name: "replace".to_string(),
          required: false,
        },
      ],
      syntax: "label variable|define|values|list|drop|save|use ...".to_string(),
    }),
    "lasso" => Ok(CommandSchemaResult {
      arguments: vec![
        ArgumentDescriptor {
          name: "model".to_string(),
          required: true,
        },
        ArgumentDescriptor {
          name: "depvar".to_string(),
          required: true,
        },
        ArgumentDescriptor {
          name: "indepvars".to_string(),
          required: true,
        },
      ],
      help_topic,
      name: "lasso".to_string(),
      options: vec![
        OptionDescriptor {
          name: "alpha".to_string(),
          required: false,
        },
        OptionDescriptor {
          name: "noconstant".to_string(),
          required: false,
        },
      ],
      syntax: "lasso linear y xvars [, alpha(1) noconstant]".to_string(),
    }),
    "lincom" => Ok(CommandSchemaResult {
      arguments: vec![ArgumentDescriptor {
        name: "specification".to_string(),
        required: true,
      }],
      help_topic,
      name: "lincom".to_string(),
      options: vec![OptionDescriptor{name:"hr".into(),required:false}],
      syntax: "lincom spec [, hr]".to_string(),
    }),
    "line" => Ok(CommandSchemaResult {
      arguments: vec![
        ArgumentDescriptor {name: "line_variables".to_string(),required:true},
        ArgumentDescriptor {name: "x_variable".to_string(),required:true},
      ],
      help_topic,
      name:"line".to_string(),
      options:vec![
        OptionDescriptor { name: "saving".to_string(), required: true },
        OptionDescriptor { name: "noopen".to_string(), required: true },
        OptionDescriptor { name: "title".to_string(), required: false },
      ],
      syntax: "line y1 [y2 y3 y4] x, saving(\"file.svg\") noopen [title(\"text\")]".to_string(),
    }),
    "logit" => Ok(CommandSchemaResult {
      arguments: vec![
        ArgumentDescriptor {
          name: "depvar".to_string(),
          required: true,
        },
        ArgumentDescriptor {
          name: "indepvars".to_string(),
          required: false,
        },
      ],
      help_topic,
      name: "logit".to_string(),
      options: vec![
        OptionDescriptor {
          name: "robust".to_string(),
          required: false,
        },
        OptionDescriptor {
          name: "cluster".to_string(),
          required: false,
        },
        OptionDescriptor {
          name: "noconstant".to_string(),
          required: false,
        },
      ],
      syntax: "logit y x1 i.group".to_string(),
    }),
    "xtgee" => Ok(CommandSchemaResult {
      arguments: vec![ArgumentDescriptor { name:"outcome".into(),required:true },ArgumentDescriptor { name:"predictors".into(),required:true }],
      help_topic,name:"xtgee".into(),
      options: vec![OptionDescriptor { name:"family".into(),required:true },OptionDescriptor { name:"link".into(),required:true },OptionDescriptor { name:"corr".into(),required:true },OptionDescriptor { name:"id".into(),required:true },OptionDescriptor { name:"time".into(),required:false },OptionDescriptor { name:"moments".into(),required:false },OptionDescriptor { name:"sandwich".into(),required:false },OptionDescriptor { name:"covariance".into(),required:false }],
      syntax:"xtgee y xvars, family(gaussian) link(identity) corr(independent|exchangeable) id(group) | corr(ar1|unstructured) id(group) time(timevar) [moments(pooledpivot) for unstructured] [sandwich(adjusted) for Gaussian identity] | family(gaussian) link(log) corr(independent) id(group) | family(poisson) link(log) corr(exchangeable) id(group) [covariance(working|sandwich) for any GEE]".into(),
    }),
    "xtpoisson" => Ok(CommandSchemaResult {
      arguments:vec![ArgumentDescriptor {name:"outcome".into(),required:true},ArgumentDescriptor {name:"predictors".into(),required:true}],
      help_topic,name:"xtpoisson".into(),
      options:vec![OptionDescriptor {name:"fe".into(),required:false},OptionDescriptor {name:"re".into(),required:false},OptionDescriptor {name:"id".into(),required:true},OptionDescriptor {name:"distribution".into(),required:false}],
      syntax:"xtpoisson y xvars, fe|re id(group) [distribution(gamma|normal) for re]".into(),
    }),
    "clad" => Ok(CommandSchemaResult {
      name:"clad".into(),help_topic,
      arguments: ["depvar","predictor"].map(|name|ArgumentDescriptor{name:name.into(),required:true}).to_vec(),
      options:[("ll",true),("seed",true),("reps",false),("dropboundary",false)]
        .map(|(name,required)|OptionDescriptor{name:name.into(),required}).to_vec(),
      syntax:"clad y x, ll(number) seed(integer) [reps(100) dropboundary]".into(),
    }),
    "clogit" => Ok(CommandSchemaResult {
      arguments:vec![ArgumentDescriptor {name:"chosen".into(),required:true},ArgumentDescriptor {name:"predictors".into(),required:true}],
      help_topic,name:"clogit".into(),
      options:vec![OptionDescriptor {name:"group".into(),required:true},OptionDescriptor {name:"alternative".into(),required:true}],
      syntax:"clogit chosen xvars, group(id) alternative(alt)".into(),
    }),
    "nlogit" => Ok(CommandSchemaResult {
      arguments:vec![ArgumentDescriptor {name:"chosen".into(),required:true},ArgumentDescriptor {name:"lower_predictors".into(),required:true}],
      help_topic,name:"nlogit".into(),
      options:vec![OptionDescriptor {name:"group".into(),required:true},OptionDescriptor {name:"alternative".into(),required:true},OptionDescriptor {name:"nest".into(),required:true},OptionDescriptor {name:"upper".into(),required:false},OptionDescriptor {name:"nonnormalized".into(),required:false},OptionDescriptor {name:"normalized".into(),required:false},OptionDescriptor {name:"common".into(),required:false}],
      syntax:"nlogit chosen lower_vars, group(id) alternative(alt) nest(branch) [upper(vars)] (nonnormalized | normalized common)".into(),
    }),
    "ologit" => Ok(CommandSchemaResult {
      arguments:vec![ArgumentDescriptor {name:"outcome".into(),required:true},ArgumentDescriptor {name:"predictors".into(),required:true}],
      help_topic,name:"ologit".into(),
      options:vec![],
      syntax:"ologit outcome predictors".into(),
    }),
    "mlogit" => Ok(CommandSchemaResult {
      arguments: vec![ArgumentDescriptor { name:"depvar".into(),required:true },ArgumentDescriptor { name:"indepvars".into(),required:false }],
      help_topic,name:"mlogit".into(),
      options:vec![OptionDescriptor { name:"baseoutcome".into(),required:false },OptionDescriptor { name:"noconstant".into(),required:false }],
      syntax:"mlogit y [x1 x2] [, baseoutcome(integer) noconstant]".into(),
    }),
    "mkspline" => Ok(CommandSchemaResult {
      arguments: ["stub", "variable"]
        .into_iter()
        .map(|name| ArgumentDescriptor { name: name.into(), required: true })
        .collect(),
      help_topic,
      name: "mkspline".into(),
      options: ["cubic", "knots"]
        .into_iter()
        .map(|name| OptionDescriptor { name: name.into(), required: true })
        .collect(),
      syntax: "mkspline stub = variable, cubic knots(values)".into(),
    }),
    "lpoly" => Ok(CommandSchemaResult {
      arguments: ["y_variable", "x_variable"]
        .into_iter()
        .map(|name| ArgumentDescriptor { name: name.into(), required: true })
        .collect(),
      help_topic,
      name: "lpoly".into(),
      options: ["bwidth", "kernel", "generate", "degree", "at", "se", "slope", "slopese", "neighbors"]
        .into_iter()
        .map(|name| OptionDescriptor {
          name: name.into(),
          required: matches!(name, "bwidth" | "kernel" | "generate"),
        })
        .collect(),
      syntax: "lpoly y x, bwidth(h) kernel(epan2) generate(name) [degree(0|1) at(grid) se(name) slope(name) slopese(name) neighbors(name)]".into(),
    }),
    "lowess" => Ok(CommandSchemaResult {
      arguments: vec![
        ArgumentDescriptor {
          name: "y_variable".to_string(),
          required: true,
        },
        ArgumentDescriptor {
          name: "x_variable".to_string(),
          required: true,
        },
      ],
      help_topic,
      name: "lowess".to_string(),
      options: vec![OptionDescriptor {
        name: "gen".to_string(),
        required: true,
      }, OptionDescriptor {
        name: "bandwidth".to_string(),
        required: false,
      }, OptionDescriptor {
        name: "tiebounds".to_string(),
        required: false,
      }],
      syntax: "lowess y x, gen(newvar) [bandwidth=<0,1>] [tiebounds(lower upper)]".to_string(),
    }),
    "mi" => Ok(CommandSchemaResult {
      arguments: ["y", "x1", "x2"]
        .into_iter()
        .map(|name| ArgumentDescriptor { name: name.into(), required: true })
        .collect(),
      help_topic,
      name: "mi".to_string(),
      options: ["id", "seed", "imputations", "burnin", "thin", "into"]
        .into_iter()
        .map(|name| OptionDescriptor { name: name.into(), required: true })
        .chain([
          OptionDescriptor { name: "analysis".into(), required: false },
          OptionDescriptor { name: "joint".into(), required: false },
        ])
        .collect(),
      syntax: "mi gaussian y x1 x2, id(row_id) seed(integer) imputations(10) burnin(500) thin(1000) into(completed estimates [trace]) [analysis(ols|logit) joint diagnostics(draws)]".into(),
    }),
    "missing" => Ok(CommandSchemaResult {
      arguments: vec![ArgumentDescriptor {
        name: "variables".to_string(),
        required: false,
      }],
      help_topic,
      name: "missing".to_string(),
      options: vec![],
      syntax: "missing [varlist]".to_string(),
    }),
    "nbreg" => Ok(CommandSchemaResult {
      arguments: vec![
        ArgumentDescriptor {
          name: "depvar".to_string(),
          required: true,
        },
        ArgumentDescriptor {
          name: "indepvars".to_string(),
          required: false,
        },
      ],
      help_topic,
      name: "nbreg".to_string(),
      options: vec![
        OptionDescriptor {
          name: "offset".to_string(),
          required: false,
        },
        OptionDescriptor {
          name: "exposure".to_string(),
          required: false,
        },
        OptionDescriptor {
          name: "robust".to_string(),
          required: false,
        },
        OptionDescriptor {
          name: "cluster".to_string(),
          required: false,
        },
        OptionDescriptor {
          name: "noconstant".to_string(),
          required: false,
        },
      ],
      syntax: "nbreg y [x1 x2] [, offset(var) exposure(var) robust cluster(var) noconstant]".to_string(),
    }),
    "nl" => Ok(CommandSchemaResult {
      arguments: vec![ArgumentDescriptor {
        name: "formula".to_string(),
        required: true,
      }],
      help_topic,
      name: "nl".to_string(),
      options: vec![
        OptionDescriptor {
          name: "params".to_string(),
          required: true,
        },
        OptionDescriptor {
          name: "start".to_string(),
          required: true,
        },
        OptionDescriptor { name: "gaussian".to_string(), required: false },
        OptionDescriptor { name: "robust".to_string(), required: false },
        OptionDescriptor { name: "noconstant".to_string(), required: false },
      ],
      syntax: "nl y = expression, params(names) start(values) [gaussian robust noconstant]".to_string(),
    }),
    "panel" => Ok(CommandSchemaResult {
      arguments: vec![
        ArgumentDescriptor {
          name: "id_variable".to_string(),
          required: false,
        },
        ArgumentDescriptor {
          name: "time_variable".to_string(),
          required: false,
        },
      ],
      help_topic,
      name: "panel".to_string(),
      options: vec![],
      syntax: "panel [id time | clear]".to_string(),
    }),
    "poisson" => Ok(CommandSchemaResult {
      arguments: vec![
        ArgumentDescriptor {
          name: "depvar".to_string(),
          required: true,
        },
        ArgumentDescriptor {
          name: "indepvars".to_string(),
          required: false,
        },
      ],
      help_topic,
      name: "poisson".to_string(),
      options: vec![
        OptionDescriptor {
          name: "offset".to_string(),
          required: false,
        },
        OptionDescriptor {
          name: "exposure".to_string(),
          required: false,
        },
        OptionDescriptor {
          name: "robust".to_string(),
          required: false,
        },
        OptionDescriptor {
          name: "cluster".to_string(),
          required: false,
        },
        OptionDescriptor {
          name: "noconstant".to_string(),
          required: false,
        },
      ],
      syntax: "poisson y [x1 x2] [, offset(var) exposure(var) robust cluster(var) noconstant]".to_string(),
    }),
    "postlasso" => Ok(CommandSchemaResult {
      arguments: vec![
        ArgumentDescriptor {
          name: "model".to_string(),
          required: true,
        },
        ArgumentDescriptor {
          name: "depvar".to_string(),
          required: true,
        },
        ArgumentDescriptor {
          name: "indepvars".to_string(),
          required: true,
        },
      ],
      help_topic,
      name: "postlasso".to_string(),
      options: vec![
        OptionDescriptor {
          name: "alpha".to_string(),
          required: false,
        },
        OptionDescriptor {
          name: "robust".to_string(),
          required: false,
        },
        OptionDescriptor {
          name: "noconstant".to_string(),
          required: false,
        },
      ],
      syntax: "postlasso linear y xvars [, alpha(1) robust noconstant]".to_string(),
    }),
    "predict" => Ok(CommandSchemaResult {
      arguments: vec![ArgumentDescriptor {
        name: "variable".to_string(),
        required: true,
      }],
      help_topic,
      name: "predict".to_string(),
      options: vec![
        OptionDescriptor {
          name: "xb".to_string(),
          required: false,
        },
        OptionDescriptor { name: "stdp".to_string(), required: false },
        OptionDescriptor { name: "equation".to_string(), required: false },
        OptionDescriptor { name: "xbu".to_string(), required: false },
        OptionDescriptor { name: "u".to_string(), required: false },
        OptionDescriptor { name: "e".to_string(), required: false },
        OptionDescriptor { name: "theta".to_string(), required: false },
        OptionDescriptor {
          name: "residuals".to_string(),
          required: false,
        },
        OptionDescriptor {
          name: "pr".to_string(),
          required: false,
        },
        OptionDescriptor { name: "outcome".to_string(), required: false },
        OptionDescriptor { name: "mu".to_string(), required: false },
        OptionDescriptor { name: "prcond".to_string(), required: false },
        OptionDescriptor { name: "firststage".to_string(), required: false },
        OptionDescriptor { name: "mean".to_string(), required: false },
        OptionDescriptor { name: "median".to_string(), required: false },
        OptionDescriptor { name: "mills".to_string(), required: false },
        OptionDescriptor { name: "ycond".to_string(), required: false },
        OptionDescriptor { name: "yexpected".to_string(), required: false },
        OptionDescriptor { name: "expcond".to_string(), required: false },
        OptionDescriptor { name: "expall".to_string(), required: false },
        OptionDescriptor { name: "sigma".to_string(), required: false },
        OptionDescriptor { name: "hazard".to_string(), required: false },
        OptionDescriptor { name: "hazjump".to_string(), required: false },
        OptionDescriptor { name: "martingale".to_string(), required: false },
        OptionDescriptor { name: "cumhaz".to_string(), required: false },
        OptionDescriptor { name: "survival".to_string(), required: false },
        OptionDescriptor { name: "kpsurvival".to_string(), required: false },
        OptionDescriptor {
          name: "n".to_string(),
          required: false,
        },
        OptionDescriptor { name: "positive".to_string(), required: false },
        OptionDescriptor { name: "pmf".to_string(), required: false },
        OptionDescriptor { name: "se".to_string(), required: false },
        OptionDescriptor { name: "cdf".to_string(), required: false },
        OptionDescriptor { name: "interval".to_string(), required: false },
        OptionDescriptor { name: "level".to_string(), required: false },
        OptionDescriptor { name: "posterior_predictive".to_string(), required: false },
        OptionDescriptor { name: "std".to_string(), required: false },
        OptionDescriptor { name: "saving".to_string(), required: false },
      ],
      syntax: "predict newvar [, xb | stdp | xb se | xb interval | xb [interval] equation(outcome) | stdp equation(outcome) | residuals equation(outcome) | xbu | u | e | theta | residuals | pr | pr se | pr interval | pr outcome(code) [se | interval] | xb outcome(code) [se | interval] | stdp outcome(code) | prcond | prcond se | prcond interval | firststage | mean | median | mills | ycond | yexpected | expcond | expall | sigma | hazard | hazjump | martingale | cumhaz [se | interval] | survival [se | interval] | kpsurvival [se | interval] | n | positive | n interval | mu [se | interval] | pmf(k) | pmf(k) se | pmf(k) interval | cdf(k) | cdf(k) se | cdf(k) interval | posterior_predictive [std] [interval level(95)] [equation(outcome)] | posterior_predictive saving(path) [equation(outcome)]]".to_string(),
    }),
    "probit" => Ok(CommandSchemaResult {
      arguments: vec![
        ArgumentDescriptor {
          name: "depvar".to_string(),
          required: true,
        },
        ArgumentDescriptor {
          name: "indepvars".to_string(),
          required: false,
        },
      ],
      help_topic,
      name: "probit".to_string(),
      options: vec![
        OptionDescriptor {
          name: "robust".to_string(),
          required: false,
        },
        OptionDescriptor {
          name: "cluster".to_string(),
          required: false,
        },
        OptionDescriptor {
          name: "noconstant".to_string(),
          required: false,
        },
      ],
      syntax: "probit y x1 i.group".to_string(),
    }),
    "qreg" => Ok(CommandSchemaResult {
      arguments: vec![
        ArgumentDescriptor {
          name: "depvar".to_string(),
          required: true,
        },
        ArgumentDescriptor {
          name: "indepvars".to_string(),
          required: true,
        },
      ],
      help_topic,
      name: "qreg".to_string(),
      options: vec![
        OptionDescriptor {
          name: "quantile".to_string(),
          required: false,
        },
        OptionDescriptor {
          name: "robust".to_string(),
          required: false,
        },
        OptionDescriptor {
          name: "cluster".to_string(),
          required: false,
        },
        OptionDescriptor {
          name: "noconstant".to_string(),
          required: false,
        },
      ],
      syntax: "qreg y xvars [, quantile(value) robust | cluster(unit) noconstant]".to_string(),
    }),
    "maxscore" => Ok(CommandSchemaResult {
      arguments: vec![
        ArgumentDescriptor {
          name: "binary_y".to_string(),
          required: true,
        },
        ArgumentDescriptor {
          name: "continuous_x".to_string(),
          required: true,
        },
      ],
      help_topic,
      name: "maxscore".to_string(),
      options: vec![],
      syntax: "maxscore binary_y continuous_x".to_string(),
    }),
    "qregplot" => Ok(CommandSchemaResult {
      arguments: vec![
        ArgumentDescriptor {
          name: "depvar".to_string(),
          required: true,
        },
        ArgumentDescriptor {
          name: "indepvars".to_string(),
          required: true,
        },
      ],
      help_topic,
      name: "qregplot".to_string(),
      options: vec![
        OptionDescriptor { name: "coefficient".into(), required: true },
        OptionDescriptor { name: "quantiles".into(), required: true },
        OptionDescriptor { name: "seed".into(), required: true },
        OptionDescriptor { name: "reps".into(), required: false },
        OptionDescriptor { name: "noconstant".into(), required: false },
        OptionDescriptor { name: "cluster".into(), required: false },
        OptionDescriptor { name: "simultaneous".into(), required: false },
        OptionDescriptor { name: "saving".into(), required: true },
        OptionDescriptor { name: "noopen".into(), required: true },
        OptionDescriptor { name: "title".into(), required: false },
      ],
      syntax: "qregplot y xvars, coefficient(x) quantiles(values) seed(integer) [reps(200) noconstant cluster(unit) simultaneous] saving(\"file.svg\") noopen [title(\"text\")]".to_string(),
    }),
    "quit" => Ok(CommandSchemaResult {
      arguments: vec![],
      help_topic,
      name: "quit".to_string(),
      options: vec![],
      syntax: "quit".to_string(),
    }),
    "recode" => Ok(CommandSchemaResult {
      arguments: vec![
        ArgumentDescriptor {
          name: "variable".to_string(),
          required: true,
        },
        ArgumentDescriptor {
          name: "rules".to_string(),
          required: true,
        },
      ],
      help_topic,
      name: "recode".to_string(),
      options: vec![OptionDescriptor {
        name: "generate".to_string(),
        required: false,
      }],
      syntax: "recode varname (rules) [, generate(newvar)]".to_string(),
    }),
    "reg3" => Ok(CommandSchemaResult {
      arguments:vec![ArgumentDescriptor {name:"equations".into(), required:true}],
      help_topic,
      name:"reg3".into(),
      options:["endog","exog","ireg3"].into_iter().map(|name|OptionDescriptor{name:name.into(),required:false}).collect(),
      syntax:"reg3 (outcome predictors) (outcome predictors) [...] [, endog(variables) exog(instruments) ireg3]".into(),
    }),
    "regress" => Ok(CommandSchemaResult {
      arguments: vec![
        ArgumentDescriptor {
          name: "depvar".to_string(),
          required: true,
        },
        ArgumentDescriptor {
          name: "indepvars".to_string(),
          required: true,
        },
      ],
      help_topic,
      name: "regress".to_string(),
      options: vec![
        OptionDescriptor {
          name: "robust".to_string(),
          required: false,
        },
        OptionDescriptor {
          name: "cluster".to_string(),
          required: false,
        },
        OptionDescriptor {
          name: "noconstant".to_string(),
          required: false,
        },
        OptionDescriptor {
          name: "wls".to_string(),
          required: false,
        },
        OptionDescriptor {
          name: "gls".to_string(),
          required: false,
        },
      ],
      syntax: "regress y xvars [if expr] [, robust cluster(var) noconstant wls(var) gls(var)]; xvars may include i.var or ib(level).var".to_string(),
    }),
    "rename" => Ok(CommandSchemaResult {
      arguments: vec![
        ArgumentDescriptor {
          name: "old_name".to_string(),
          required: true,
        },
        ArgumentDescriptor {
          name: "new_name".to_string(),
          required: true,
        },
      ],
      help_topic,
      name: "rename".to_string(),
      options: vec![],
      syntax: "rename oldvar newvar".to_string(),
    }),
    "replace" => Ok(CommandSchemaResult {
      arguments: vec![
        ArgumentDescriptor {
          name: "variable".to_string(),
          required: true,
        },
        ArgumentDescriptor {
          name: "expression".to_string(),
          required: true,
        },
      ],
      help_topic,
      name: "replace".to_string(),
      options: vec![OptionDescriptor {
        name: "if".to_string(),
        required: false,
      }],
      syntax: "replace oldvar = exp [if exp]".to_string(),
    }),
    "reshape" => Ok(CommandSchemaResult {
      arguments: vec![
        ArgumentDescriptor {
          name: "direction".to_string(),
          required: true,
        },
        ArgumentDescriptor {
          name: "stub".to_string(),
          required: true,
        },
      ],
      help_topic,
      name: "reshape".to_string(),
      options: vec![
        OptionDescriptor {
          name: "i".to_string(),
          required: true,
        },
        OptionDescriptor {
          name: "j".to_string(),
          required: true,
        },
      ],
      syntax: "reshape long|wide stub, i(vars) j(var)".to_string(),
    }),
    "ridge" => Ok(CommandSchemaResult {
      arguments: vec![
        ArgumentDescriptor {
          name: "model".to_string(),
          required: true,
        },
        ArgumentDescriptor {
          name: "depvar".to_string(),
          required: true,
        },
        ArgumentDescriptor {
          name: "indepvars".to_string(),
          required: true,
        },
      ],
      help_topic,
      name: "ridge".to_string(),
      options: vec![
        OptionDescriptor {
          name: "alpha".to_string(),
          required: false,
        },
        OptionDescriptor {
          name: "noconstant".to_string(),
          required: false,
        },
      ],
      syntax: "ridge linear y xvars [, alpha(1) noconstant]".to_string(),
    }),
    "run" => Ok(CommandSchemaResult {
      arguments: vec![ArgumentDescriptor {
        name: "filename".to_string(),
        required: true,
      }],
      help_topic,
      name: "run".to_string(),
      options: vec![],
      syntax: "run filename".to_string(),
    }),
    "save" => Ok(CommandSchemaResult {
      arguments: vec![ArgumentDescriptor {
        name: "filename".to_string(),
        required: true,
      }],
      help_topic,
      name: "save".to_string(),
      options: vec![OptionDescriptor { name:"replace".to_string(), required:false }],
      syntax: "save filename [, replace]".to_string(),
    }),
    "scatter" => Ok(CommandSchemaResult {
      arguments: vec![
        ArgumentDescriptor {
          name: "y_variable".to_string(),
          required: true,
        },
        ArgumentDescriptor {
          name: "x_variable".to_string(),
          required: true,
        },
      ],
      help_topic,
      name: "scatter".to_string(),
      options: vec![
        OptionDescriptor { name: "saving".to_string(), required: true },
        OptionDescriptor { name: "noopen".to_string(), required: true },
        OptionDescriptor { name: "lines".to_string(), required: false },
        OptionDescriptor { name: "jitter".to_string(), required: false },
        OptionDescriptor { name: "title".to_string(), required: false },
      ],
      syntax: "scatter yvar xvar, saving(\"file.svg\") noopen [lines(varlist) jitter(number) title(\"text\")]".to_string(),
    }),
    "select" => Ok(CommandSchemaResult {
      arguments: vec![ArgumentDescriptor {
        name: "variables".to_string(),
        required: true,
      }],
      help_topic,
      name: "select".to_string(),
      options: vec![],
      syntax: "select varlist".to_string(),
    }),
    "set" => Ok(CommandSchemaResult {
      arguments: vec![
        ArgumentDescriptor {
          name: "name".to_string(),
          required: true,
        },
        ArgumentDescriptor {
          name: "value".to_string(),
          required: true,
        },
      ],
      help_topic,
      name: "set".to_string(),
      options: vec![],
      syntax: "set name value".to_string(),
    }),
    "sktest"=>Ok(CommandSchemaResult{
      arguments:vec![ArgumentDescriptor{name:"variables".into(),required:true}],help_topic,name:name.to_owned(),
      options:vec![OptionDescriptor{name:"noadjust".into(),required:false}],
      syntax:"sktest varlist [if expr] [, noadjust]".into(),
    }),
    "sort" => Ok(CommandSchemaResult {
      arguments: vec![ArgumentDescriptor {
        name: "variables".to_string(),
        required: true,
      }],
      help_topic,
      name: "sort".to_string(),
      options: vec![],
      syntax: "sort varlist".to_string(),
    }),
    "spregress" => Ok(CommandSchemaResult {
      arguments: vec![
        ArgumentDescriptor {
          name: "depvar".to_string(),
          required: true,
        },
        ArgumentDescriptor {
          name: "indepvars".to_string(),
          required: false,
        },
      ],
      help_topic,
      name: "spregress".to_string(),
      options: vec![
        OptionDescriptor {
          name: "coord".to_string(),
          required: false,
        },
        OptionDescriptor {
          name: "weights".to_string(),
          required: false,
        },
        OptionDescriptor {
          name: "id".to_string(),
          required: false,
        },
        OptionDescriptor {
          name: "contiguity".to_string(),
          required: false,
        },
        OptionDescriptor {
          name: "knn".to_string(),
          required: false,
        },
        OptionDescriptor {
          name: "model".to_string(),
          required: false,
        },
        OptionDescriptor {
          name: "robust".to_string(),
          required: false,
        },
      ],
      syntax: "spregress y x, coord(lat lon)".to_string(),
    }),
    "sql" => Ok(CommandSchemaResult {
      arguments: vec![ArgumentDescriptor {
        name: "query".to_string(),
        required: true,
      }],
      help_topic,
      name: "sql".to_string(),
      options: vec![],
      syntax: "sql query".to_string(),
    }),
    "sqreg" => Ok(CommandSchemaResult {
      arguments: vec![
        ArgumentDescriptor { name: "depvar".to_string(), required: true },
        ArgumentDescriptor { name: "indepvars".to_string(), required: true },
      ],
      help_topic,
      name: "sqreg".to_string(),
      options: vec![
        OptionDescriptor { name: "quantiles".to_string(), required: true },
        OptionDescriptor { name: "seed".to_string(), required: true },
        OptionDescriptor { name: "reps".to_string(), required: false },
        OptionDescriptor { name: "cluster".to_string(), required: false },
        OptionDescriptor { name: "noconstant".to_string(), required: false },
      ],
      syntax: "sqreg y xvars, quantiles(values) seed(integer) [reps(200) cluster(unit) noconstant]".to_string(),
    }),
    "status" => Ok(CommandSchemaResult {
      arguments: vec![],
      help_topic,
      name: "status".to_string(),
      options: vec![],
      syntax: "status".to_string(),
    }),
    "stcif" => Ok(CommandSchemaResult {
      arguments: vec![
        ArgumentDescriptor { name: "time_variable".to_string(), required: true },
        ArgumentDescriptor { name: "cause_variable".to_string(), required: true },
      ],
      help_topic,
      name: "stcif".to_string(),
      options: vec![],
      syntax: "stcif time cause".to_string(),
    }),
    "stcox" => Ok(CommandSchemaResult {
      arguments: vec![ArgumentDescriptor { name: "time_variable".to_string(), required: false }, ArgumentDescriptor { name: "variables".to_string(), required: false }],
      help_topic,
      name: "stcox".to_string(),
      options: ["failure","enter","robust","cluster","strata","breslow","efron","exactp","kp","hr","nohr"].into_iter().map(|name|OptionDescriptor{name:name.into(),required:false}).collect(),
      syntax: "stcox time [vars], failure(event) [enter(start)] [robust | cluster(group)] [strata(group)] [breslow | efron | exactp] [kp] [hr | nohr] | stcox [vars] [, robust | cluster(group)] [strata(group)] [breslow | efron | exactp] [kp] [hr | nohr] (after stset)".to_string(),
    }),
    "stdescribe"|"stdes" =>Ok(CommandSchemaResult{arguments:vec![],help_topic,name:name.to_owned(),options:vec![],syntax:name.to_owned()}),
    "stsum"=>Ok(CommandSchemaResult{arguments:vec![],help_topic,name:name.to_owned(),
       options:vec![OptionDescriptor{name:"by".into(),required:false}],
       syntax:"stsum [, by(group)]".into()}),
    "streg" => Ok(CommandSchemaResult {
      arguments: vec![
        ArgumentDescriptor {
          name: "time_variable".to_string(),
          required: false,
        },
        ArgumentDescriptor {
          name: "variables".to_string(),
          required: false,
        },
      ],
      help_topic,
      name: "streg".to_string(),
      options: vec![
        OptionDescriptor {
          name: "failure".to_string(),
          required: false,
        },
        OptionDescriptor {
          name: "dist".to_string(),
          required: true,
        },
        OptionDescriptor {name:"robust".into(), required:false},
        OptionDescriptor {name:"noconstant".into(), required:false},
        OptionDescriptor {name:"hr".into(),required:false},
        OptionDescriptor {name:"nohr".into(), required:false},
        OptionDescriptor {name:"cluster".into(), required:false},
        OptionDescriptor {
          name: "frailty".to_string(),
          required: false,
        },
      ],
      syntax: "streg time [vars], failure(var) dist(exponential) [robust | cluster(group)] [hr | nohr] [noconstant] [frailty(invgauss)] | streg time vars, failure(var) dist(weibull) [hr | nohr] [robust noconstant frailty(invgauss)] | streg time vars, failure(var) dist(gompertz) [hr | nohr] [robust noconstant] | streg [vars], dist(name) [options] (after stset)".to_string(),
    }),
    "sts"=>Ok(CommandSchemaResult{
      arguments:vec![ArgumentDescriptor{name:"action".into(),required:true},ArgumentDescriptor{name:"target".into(),required:false},ArgumentDescriptor{name:"statistic".into(),required:false},ArgumentDescriptor{name:"group".into(),required:false}],
      name:"sts".into(),help_topic,
      options:["survival","failure","cumhaz","na","by","level","ci","gwood","cna","saving","noopen","title","xtitle","ytitle","logrank","wilcoxon","tware","peto","strata"].into_iter().map(|name|OptionDescriptor{name:name.into(),required:false}).collect(),
      syntax:"sts test group [, logrank | wilcoxon | tware | peto] [strata(variable)] | sts list [, survival | failure | na] [by(group) level(95)] | sts generate target = statistic [, by(group) level(95)] | sts graph [, failure | na] [ci by(group) level(95) saving(\"file.svg\") noopen]".into(),
    }),
    "stset"=>Ok(CommandSchemaResult{
      arguments:vec![ArgumentDescriptor{name:"time_variable".into(),required:false}],
      name:"stset".into(),help_topic,
      options:["failure","fail","enter","id","clear"].into_iter().map(|name|OptionDescriptor{name:name.into(),required:false}).collect(),
      syntax:"stset time [, failure(event) enter(start) id(subject)] | stset | stset, clear".into(),
    }),
    "sureg" => Ok(CommandSchemaResult {
      arguments:vec![ArgumentDescriptor {name:"equations".into(), required:true}],
      help_topic,
      name:"sureg".into(),
      options:["corr","isure"].into_iter().map(|name|OptionDescriptor{name:name.into(),required:false}).collect(),
      syntax:"sureg (outcome predictors) (outcome predictors) [...] [, isure corr]".into(),
    }),
    "svy" => Ok(CommandSchemaResult {
      arguments: ["statistic", "variables"]
        .into_iter()
        .map(|name| ArgumentDescriptor {name:name.into(), required:true})
        .collect(),
      help_topic,
      name: "svy".into(),
      options: vec![OptionDescriptor {name:"subpop".into(), required:false}],
      syntax: "svy [, subpop(indicator)]: mean|total variable [variables] | regress outcome predictor [predictors] | logit|logistic|probit|poisson outcome predictor [predictors]".into(),
    }),
    "svyset" => Ok(CommandSchemaResult {
      arguments: vec![ArgumentDescriptor { name:"psu".into(), required:false }],
      help_topic,
      name: "svyset".into(),
      options: ["pweight", "strata", "clear"]
        .into_iter()
        .map(|name| OptionDescriptor {name:name.into(), required:false})
        .collect(),
      syntax: "svyset [psu [pweight=weight] [, strata(group)]] | svyset, clear".into(),
    }),
    "summarize" => Ok(CommandSchemaResult {
      arguments: vec![ArgumentDescriptor {
        name: "variables".to_string(),
        required: false,
      }],
      help_topic,
      name: "summarize".to_string(),
      options: vec![OptionDescriptor { name: "detail".to_string(), required: false }],
      syntax: "summarize [varlist] [if expr] [, detail]".to_string(),
    }),
    "tabulate" => Ok(CommandSchemaResult {
      arguments: vec![ArgumentDescriptor {
        name: "variable".to_string(),
        required: true,
      }],
      help_topic,
      name: "tabulate".to_string(),
      options: vec![
        OptionDescriptor {
          name: "missing".to_string(),
          required: false,
        },
        OptionDescriptor {
          name: "values".to_string(),
          required: false,
        },
        OptionDescriptor {
          name: "stat".to_string(),
          required: false,
        },
        OptionDescriptor { name: "row".to_string(), required: false },
        OptionDescriptor { name: "col".to_string(), required: false },
        OptionDescriptor { name: "nolabel".to_string(), required: false },
        OptionDescriptor { name: "rows".to_string(), required: false },
        OptionDescriptor { name: "columns".to_string(), required: false },
      ],
      syntax: "tabulate rowvar [colvar] [if expr] [, row col missing nolabel] | tabulate [if expr], rows(rowvar) [columns(colvar)] [row col missing nolabel]".to_string(),
    }),
    "tail" => Ok(CommandSchemaResult {
      arguments: vec![ArgumentDescriptor {
        name: "n".to_string(),
        required: false,
      }],
      help_topic,
      name: "tail".to_string(),
      options: vec![],
      syntax: "tail [N]".to_string(),
    }),
    "test" => Ok(CommandSchemaResult {
      arguments: vec![ArgumentDescriptor {
        name: "specification".to_string(),
        required: true,
      }],
      help_topic,
      name: "test".to_string(),
      options: vec![],
      syntax: "test spec".to_string(),
    }),
    "truncreg" => Ok(CommandSchemaResult {
      arguments: vec![ArgumentDescriptor {name:"depvar".into(),required:true},ArgumentDescriptor {name:"indepvars".into(),required:true}],
      help_topic,name:"truncreg".into(),
      options:vec![OptionDescriptor{name:"ll".into(),required:true},OptionDescriptor{name:"noconstant".into(),required:false}],
      syntax:"truncreg y x1 x2, ll(number) [noconstant]".into(),
    }),
    "tobit" => Ok(CommandSchemaResult {
      arguments: vec![
        ArgumentDescriptor {
          name: "depvar".to_string(),
          required: true,
        },
        ArgumentDescriptor {
          name: "indepvars".to_string(),
          required: true,
        },
      ],
      help_topic,
      name: "tobit".to_string(),
      options: vec![
        OptionDescriptor {
          name: "ll".to_string(),
          required: true,
        },
        OptionDescriptor {
          name: "ul".to_string(),
          required: false,
        },
        OptionDescriptor {
          name: "robust".to_string(),
          required: false,
        },
        OptionDescriptor {
          name: "cluster".to_string(),
          required: false,
        },
        OptionDescriptor {
          name: "noconstant".to_string(),
          required: false,
        },
      ],
      syntax: "tobit y x1 x2, ll(number) [noconstant]".to_string(),
    }),
    "ttest" => Ok(CommandSchemaResult {
      arguments: vec![ArgumentDescriptor {
        name: "variable".to_string(),
        required: true,
      }],
      help_topic,
      name: "ttest".to_string(),
      options: vec![
        OptionDescriptor {
          name: "by".to_string(),
          required: false,
        },
        OptionDescriptor {
          name: "welch".to_string(),
          required: false,
        },
        OptionDescriptor {
          name: "unequal".to_string(),
          required: false,
        },
      ],
      syntax: "ttest x == value | ttest x == y | ttest x, by(group) [welch | unequal]".to_string(),
    }),
    "use" => Ok(CommandSchemaResult {
      arguments: vec![ArgumentDescriptor {
        name: "path".to_string(),
        required: true,
      }],
      help_topic,
      name: "use".to_string(),
      options: vec![
        OptionDescriptor {
          name: "lazy".to_string(),
          required: false,
        },
        OptionDescriptor {
          name: "engine".to_string(),
          required: false,
        },
        OptionDescriptor {
          name: "delimiter".to_string(),
          required: false,
        },
        OptionDescriptor {
          name: "has_header".to_string(),
          required: false,
        },
      ],
      syntax: "use <path>".to_string(),
    }),
    "xtabond" => Ok(CommandSchemaResult {
      arguments: vec![
        ArgumentDescriptor {
          name: "depvar".to_string(),
          required: true,
        },
        ArgumentDescriptor {
          name: "indepvars".to_string(),
          required: false,
        },
      ],
      help_topic,
      name: "xtabond".to_string(),
      options: [
        ("id", false), ("time", false), ("lags", false), ("instlag", false),
        ("maxlag", false), ("collapse", false), ("twostep", false), ("robust", false),
        ("predetermined", false), ("endogenous", false), ("timeeffects", false),
        ("system", false),
      ].into_iter().map(|(name, required)| OptionDescriptor {
        name: name.to_string(), required,
      }).collect(),
      syntax: "xtabond y [xvars] [, [id(unit) time(period)] [lags(n) instlag(n) maxlag(n) collapse twostep robust predetermined(varlist) endogenous(varlist) timeeffects system]]".to_string(),
    }),
    "xtdata" => Ok(CommandSchemaResult {
      arguments: vec![ArgumentDescriptor {
        name: "variables".to_string(),
        required: true,
      }],
      help_topic,
      name: "xtdata".to_string(),
      options: vec![
        OptionDescriptor {
          name: "within".to_string(),
          required: false,
        },
        OptionDescriptor {
          name: "between".to_string(),
          required: false,
        },
        OptionDescriptor {name:"lag".to_string(),required:false},
        OptionDescriptor {name:"lead".to_string(),required:false},
        OptionDescriptor {name:"diff".to_string(),required:false},
      ],
      syntax: "xtdata varlist, within|between|lag(k)|lead(k)|diff(k)".to_string(),
    }),
    "psbalance" => Ok(CommandSchemaResult {
      name: name.to_owned(),
      help_topic,
      arguments: ["treatment", "score", "covariates"].into_iter().map(|name| ArgumentDescriptor {
        name: name.into(), required: true,
      }).collect(),
      options: ["blocks(#)", "alpha(#)", "comsup", "detail"].into_iter().map(|name| OptionDescriptor {
        name: name.into(), required: false,
      }).collect(),
      syntax: "psbalance treatment score covariates [, blocks(#) alpha(#) comsup detail]".into(),
    }),
    "psmatch" => Ok(CommandSchemaResult {
      name: name.to_owned(),
      help_topic,
      arguments: ["outcome", "treatment", "score"].into_iter().map(|name| ArgumentDescriptor {
        name: name.into(), required: true,
      }).collect(),
      options: ["nearest", "radius(#)", "fallback(nearest)", "ties(all|first)", "kernel(#)", "strata(#)", "alpha(#)", "comsup", "detail"].into_iter().map(|name| OptionDescriptor {
        name: name.into(), required: false,
      }).collect(),
      syntax: "psmatch outcome treatment score, {nearest [ties(all|first)] | radius(#) [fallback(nearest) [ties(all|first)]] | kernel(#) | strata(#) [alpha(#)]} [comsup detail]".into(),
    }),
    "xtsum" => Ok(CommandSchemaResult {
      arguments: vec![ArgumentDescriptor {
        name: "varlist".to_string(),
        required: false,
      }],
      help_topic,
      name: "xtsum".to_string(),
      options: vec![OptionDescriptor {
        name: "i(panelvar)".to_string(),
        required: true,
      }],
      syntax: "xtsum [varlist], i(panelvar)".to_string(),
    }),
    "xtdes" | "xtdescribe" => Ok(CommandSchemaResult {
      arguments: vec![],
      help_topic,
      name: name.to_owned(),
      options: vec![
        OptionDescriptor {
          name: "i(panelvar)".to_string(),
          required: true,
        },
        OptionDescriptor {
          name: "t(timevar)".to_string(),
          required: true,
        },
        OptionDescriptor {
          name: "patterns(#)".to_string(),
          required: false,
        },
      ],
      syntax: format!("{name}, i(panelvar) t(timevar) [patterns(#)]"),
    }),
    "xtlogit" => Ok(CommandSchemaResult {
      arguments: vec![
        ArgumentDescriptor {
          name: "depvar".to_string(),
          required: true,
        },
        ArgumentDescriptor {
          name: "indepvars".to_string(),
          required: true,
        },
      ],
      help_topic,
      name: "xtlogit".to_string(),
      options: vec![
        OptionDescriptor {
          name: "fe".to_string(),
          required: true,
        },
        OptionDescriptor {
          name: "robust".to_string(),
          required: false,
        },
      ],
      syntax: "xtlogit y xvars, fe [robust]".to_string(),
    }),
    "xtreg" => Ok(CommandSchemaResult {
      arguments: vec![
        ArgumentDescriptor {
          name: "depvar".to_string(),
          required: true,
        },
        ArgumentDescriptor {
          name: "indepvars".to_string(),
          required: true,
        },
      ],
      help_topic,
      name: "xtreg".to_string(),
      options: vec![
        OptionDescriptor { name: "id".to_string(), required: false },
        OptionDescriptor { name: "time".to_string(), required: false },
        OptionDescriptor {
          name: "fe".to_string(),
          required: false,
        },
        OptionDescriptor {
          name: "re".to_string(),
          required: false,
        },
        OptionDescriptor { name: "mle".to_string(), required: false },
        OptionDescriptor { name: "ht".to_string(), required: false },
        OptionDescriptor { name: "be".to_string(), required: false },
        OptionDescriptor { name: "correlated".to_string(), required: false },
        OptionDescriptor {
          name: "robust".to_string(),
          required: false,
        },
        OptionDescriptor {
          name: "cluster".to_string(),
          required: false,
        },
      ],
      syntax: "xtreg y xvars, fe|re|mle|ht|be [id(unit) time(year)] [robust | cluster(unit) | correlated(varlist)]".to_string(),
    }),
    "zinb" => Ok(CommandSchemaResult {
      arguments: vec![
        ArgumentDescriptor {
          name: "depvar".to_string(),
          required: true,
        },
        ArgumentDescriptor {
          name: "indepvars".to_string(),
          required: true,
        },
      ],
      help_topic,
      name: "zinb".to_string(),
      options: vec![
        OptionDescriptor {
          name: "inflate".to_string(),
          required: true,
        },
        OptionDescriptor {
          name: "robust".to_string(),
          required: false,
        },
        OptionDescriptor {
          name: "cluster".to_string(),
          required: false,
        },
        OptionDescriptor {
          name: "noconstant".to_string(),
          required: false,
        },
      ],
      syntax: "zinb y xvars, inflate(zvars) [robust | cluster(unit)] [noconstant]".to_string(),
    }),
    "zip" => Ok(CommandSchemaResult {
      arguments: vec![
        ArgumentDescriptor {
          name: "depvar".to_string(),
          required: true,
        },
        ArgumentDescriptor {
          name: "indepvars".to_string(),
          required: true,
        },
      ],
      help_topic,
      name: "zip".to_string(),
      options: vec![
        OptionDescriptor {
          name: "inflate".to_string(),
          required: true,
        },
        OptionDescriptor {
          name: "robust".to_string(),
          required: false,
        },
        OptionDescriptor {
          name: "cluster".to_string(),
          required: false,
        },
        OptionDescriptor {
          name: "noconstant".to_string(),
          required: false,
        },
      ],
      syntax: "zip y xvars, inflate(zvars) [robust | cluster(unit)] [noconstant]".to_string(),
    }),
    _ => Err(format!("unknown command name: {name}")),
  }
}

pub fn help_topic_result(topic: &str) -> Result<HelpTopicResult, String> {
  let normalized = topic.trim().to_ascii_lowercase();
  if normalized.is_empty() {
    return Err("help topic cannot be empty".to_string());
  }
  let help_topics = available_help_topics();
  if !help_topics.contains(&normalized.as_str()) {
    return Err(format!("unknown help topic: {normalized}"));
  }
  let text = match load_help_topic_text(&normalized) {
    Some(txt) => txt.to_string(),
    None => return Err(format!("unable to load help topic: {normalized}")),
  };
  Ok(HelpTopicResult {
    help_topic: normalized,
    text,
  })
}

pub fn preview_command_name(command_text: &str) -> String {
  let trimmed = command_text.trim();
  if trimmed.is_empty() {
    return String::new();
  }
  let first_token = trimmed
    .split_whitespace()
    .next()
    .unwrap_or("")
    .to_ascii_lowercase();
  if first_token == "?" {
    return "help".to_string();
  }
  first_token.trim_end_matches([',', ':']).to_string()
}

pub fn explain_result(command_text: &str) -> Result<CommandExplainResult, (String, &'static str)> {
  match tabdat_language::parse_command(command_text) {
    Ok(_) => Ok(CommandExplainResult {
      command_name: preview_command_name(command_text),
      execution: "not_run".to_string(),
    }),
    Err(err) => Err((err.to_string(), "ParseError")),
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn test_catalog_counts_and_sorting() {
    let catalog = command_catalog_result();
    assert_eq!(catalog.commands.len(), COMMAND_NAMES.len());
    assert_eq!(
      catalog
        .commands
        .iter()
        .find(|c| c.name == "xtpoisson")
        .unwrap()
        .help_topic
        .as_deref(),
      Some("xtpoisson")
    );
    assert_eq!(
      catalog
        .commands
        .iter()
        .find(|e| e.name == "stcox")
        .unwrap()
        .help_topic
        .as_deref(),
      Some("stcox")
    );
    assert_eq!(
      catalog
        .commands
        .iter()
        .find(|e| e.name == "truncreg")
        .unwrap()
        .help_topic
        .as_deref(),
      Some("truncreg")
    );
    for window in catalog.commands.windows(2) {
      assert!(window[0].name < window[1].name);
    }
    // Implemented post-estimation topics are linked; catalog membership alone
    // still does not imply execution or packaged help for every command.
    let lincom_entry = catalog
      .commands
      .iter()
      .find(|e| e.name == "lincom")
      .unwrap();
    assert_eq!(lincom_entry.help_topic.as_deref(), Some("lincom"));
    assert_eq!(
      catalog
        .commands
        .iter()
        .find(|entry| entry.name == "test")
        .unwrap()
        .help_topic
        .as_deref(),
      Some("test")
    );
    assert_eq!(
      catalog
        .commands
        .iter()
        .find(|entry| entry.name == "ttest")
        .unwrap()
        .help_topic
        .as_deref(),
      Some("ttest")
    );
    let summarize_entry = catalog
      .commands
      .iter()
      .find(|e| e.name == "summarize")
      .unwrap();
    assert_eq!(summarize_entry.help_topic.as_deref(), Some("summarize"));
    let xtsum_entry = catalog
      .commands
      .iter()
      .find(|entry| entry.name == "xtsum")
      .unwrap();
    assert_eq!(xtsum_entry.help_topic.as_deref(), Some("xtsum"));
    let xtsum_schema = describe_command_result("xtsum").unwrap();
    assert_eq!(xtsum_schema.syntax, "xtsum [varlist], i(panelvar)");
    assert_eq!(xtsum_schema.options.len(), 1);
    assert_eq!(xtsum_schema.options[0].name, "i(panelvar)");
    for name in ["xtdes", "xtdescribe"] {
      let entry = catalog
        .commands
        .iter()
        .find(|entry| entry.name == name)
        .unwrap();
      assert_eq!(entry.help_topic.as_deref(), Some(name));
      let schema = describe_command_result(name).unwrap();
      assert_eq!(
        schema.syntax,
        format!("{name}, i(panelvar) t(timevar) [patterns(#)]")
      );
      assert_eq!(schema.options.len(), 3);
    }
  }

  #[test]
  fn poisson_and_nbreg_schemas_advertise_exposure() {
    for command in ["poisson", "nbreg"] {
      let schema = describe_command_result(command).unwrap();
      assert!(schema.syntax.contains("exposure(var)"));
      assert!(
        schema
          .options
          .iter()
          .any(|option| option.name == "exposure" && !option.required)
      );
    }
  }

  #[test]
  fn test_command_effects_coverage() {
    let effects = command_effect_catalog_result();
    assert_eq!(effects.commands.len(), COMMAND_NAMES.len());
    assert_eq!(
      effects
        .commands
        .iter()
        .find(|c| c.name == "xtpoisson")
        .unwrap()
        .effects,
      vec![CommandEffect::Read]
    );
    assert_eq!(
      effects
        .commands
        .iter()
        .find(|entry| entry.name == "xtsum")
        .unwrap()
        .effects,
      vec![CommandEffect::Read]
    );
    assert_eq!(
      effects
        .commands
        .iter()
        .find(|e| e.name == "stcox")
        .unwrap()
        .effects,
      vec![CommandEffect::Read]
    );
    assert_eq!(
      effects
        .commands
        .iter()
        .find(|e| e.name == "truncreg")
        .unwrap()
        .effects,
      vec![CommandEffect::Read]
    );
    let valid_categories = ["read", "write", "control", "plot", "unknown"];
    for entry in &effects.commands {
      assert!(!entry.effects.is_empty());
      for eff in &entry.effects {
        assert!(valid_categories.contains(&eff.as_str()));
      }
    }
  }

  #[test]
  fn test_describe_command() {
    let summarize = describe_command_result("summarize").unwrap();
    assert_eq!(summarize.name, "summarize");
    assert_eq!(summarize.help_topic.as_deref(), Some("summarize"));
    assert_eq!(summarize.arguments.len(), 1);
    assert_eq!(summarize.arguments[0].name, "variables");
    assert!(!summarize.arguments[0].required);
    assert_eq!(summarize.options.len(), 1);
    assert_eq!(summarize.options[0].name, "detail");
    assert!(!summarize.options[0].required);

    assert_eq!(
      describe_command_result("   ").unwrap_err(),
      "command name cannot be empty"
    );
    assert_eq!(
      describe_command_result("does_not_exist").unwrap_err(),
      "unknown command name: does_not_exist"
    );
  }

  #[test]
  fn test_explain_result() {
    let res = explain_result("summarize age").unwrap();
    assert_eq!(res.command_name, "summarize");
    assert_eq!(res.execution, "not_run");

    let err = explain_result("not_a_valid_command").unwrap_err();
    assert_eq!(err.1, "ParseError");
    assert!(err.0.contains("unknown command"));
  }
}

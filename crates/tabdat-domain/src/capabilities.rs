use crate::Command;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CommandEffect {
  Read,
  Write,
  Control,
  Plot,
  Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Capability {
  Data,
  FileIo,
  Network,
  LinearStatistics,
  ClassicalStatistics,
  Bayesian,
  Spatial,
  Plotting,
  Mcp,
}

impl CommandEffect {
  pub fn as_str(self) -> &'static str {
    match self {
      Self::Read => "read",
      Self::Write => "write",
      Self::Control => "control",
      Self::Plot => "plot",
      Self::Unknown => "unknown",
    }
  }
}

impl Command {
  pub fn name(&self) -> &'static str {
    match self {
      Command::Help { .. } => "help",
      Command::Status => "status",
      Command::Exit => "exit",
      Command::Describe => "describe",
      Command::Doctor => "doctor",
      Command::HetTest { .. } => "hettest",
      Command::SkTest { .. } => "sktest",
      Command::Condition { .. } => "condition",
      Command::Correlate { .. } => "correlate",
      Command::Summarize { .. } | Command::SummarizeQuery { .. } => "summarize",
      Command::RowFilter { action, .. } => match action {
        crate::RowFilterAction::Keep => "keep",
        crate::RowFilterAction::Drop => "drop",
      },
      Command::Codebook { .. } => "codebook",
      Command::Datasignature => "datasignature",
      Command::Assert { .. } => "assert",
      Command::Generate { .. } => "generate",
      Command::Replace { .. } => "replace",
      Command::Keep { .. } => "keep",
      Command::Drop { .. } => "drop",
      Command::Missing { .. } => "missing",
      Command::Duplicates { .. } => "duplicates",
      Command::Isid { .. } => "isid",
      Command::Select { .. } => "select",
      Command::Sort { .. } => "sort",
      Command::Gsort { .. } => "gsort",
      Command::Recode { .. } => "recode",
      Command::Encode { .. } => "encode",
      Command::Decode { .. } => "decode",
      Command::Label { .. } => "label",
      Command::Tabulate { .. } | Command::TabulateQuery { .. } => "tabulate",
      Command::Join { .. } => "join",
      Command::Append { .. } => "append",
      Command::Reshape { .. } => "reshape",
      Command::Panel { .. } => "panel",
      Command::Sureg { .. } => "sureg",
      Command::Reg3 { .. } => "reg3",
      Command::Svyset { .. } => "svyset",
      Command::Svy { .. } | Command::SvyRegress { .. } | Command::SvyGlm { .. } => "svy",
      Command::XtData { .. } => "xtdata",
      Command::PsBalance { .. } => "psbalance",
      Command::PsMatch { .. } => "psmatch",
      Command::XtSum { .. } => "xtsum",
      Command::XtDes { .. } => "xtdes",
      Command::IvRegress { .. } => "ivregress",
      Command::XtReg { .. } => "xtreg",
      Command::XtAbond { .. } => "xtabond",
      Command::XtLogit { .. } => "xtlogit",
      Command::Lowess { .. } => "lowess",
      Command::Lpoly { .. } => "lpoly",
      Command::Mkspline { .. } => "mkspline",
      Command::Did { .. } => "did",
      Command::DrDid { .. } => "drdid",
      Command::Dml { .. } => "dml",
      Command::FracReg { .. } => "fracreg",
      Command::EivLogit { .. } => "eivlogit",
      Command::IvProbit { .. } => "ivprobit",
      Command::CfRegress { .. } => "cfregress",
      Command::Lincom { .. } => "lincom",
      Command::Test { .. } => "test",
      Command::Histogram { .. } => "histogram",
      Command::Scatter { .. } => "scatter",
      Command::Line { .. } => "line",
      Command::Bar { .. } => "bar",
      Command::BayesPlot { .. } => "bayesplot",
      Command::Estat { .. } => "estat",
      Command::Estimates { .. } => "estimates",
      Command::Ttest { .. } => "ttest",
      Command::By { .. } => "by",
      Command::Collapse { .. } => "collapse",
      Command::Rename { .. } => "rename",
      Command::Run { .. } => "run",
      Command::Set { .. } => "set",
      Command::Save { .. } => "save",
      Command::Export { .. } => "export",
      Command::Use { .. } => "use",
      Command::Count | Command::CountQuery { .. } => "count",
      Command::Head { .. } => "head",
      Command::Tail { .. } => "tail",
      Command::Sql { .. } => "sql",
      Command::Regress { .. } | Command::RegressQuery { .. } => "regress",
      Command::BootstrapDraws { .. }
      | Command::Bootstrap { .. }
      | Command::PoissonBootstrap { .. }
      | Command::ConditionalPoissonBootstrap { .. }
      | Command::GammaPoissonBootstrap { .. }
      | Command::NormalPoissonBootstrap { .. }
      | Command::Ar1GeeBootstrap { .. }
      | Command::PooledPivotStability { .. }
      | Command::ExchangeableGeeBootstrap { .. }
      | Command::PsMatchBootstrap { .. }
      | Command::QuantileBootstrap { .. } => "bootstrap",
      Command::Logit { .. } => "logit",
      Command::Probit { .. } => "probit",
      Command::Mlogit { .. } => "mlogit",
      Command::Ologit { .. } => "ologit",
      Command::Clogit { .. } => "clogit",
      Command::Nlogit { .. } | Command::NlogitNormalizedCommon(..) => "nlogit",
      Command::Poisson { .. } => "poisson",
      Command::XtPoisson { .. } => "xtpoisson",
      Command::XtGee { .. } | Command::XtGeeGaussianLog { .. } | Command::XtGeePoisson { .. } => {
        "xtgee"
      }
      Command::Nbreg { .. } => "nbreg",
      Command::Hurdle { .. } => "hurdle",
      Command::Zip { .. } => "zip",
      Command::Zinb { .. } => "zinb",
      Command::Clad { .. } => "clad",
      Command::Qreg { .. } => "qreg",
      Command::Sqreg { .. } => "sqreg",
      Command::MaximumScore { .. } => "maxscore",
      Command::QregPlot { .. } => "qregplot",
      Command::Tobit { .. } => "tobit",
      Command::Truncreg { .. } => "truncreg",
      Command::Heckman { .. } => "heckman",
      Command::Nl { .. } => "nl",
      Command::Stset { .. } => "stset",
      Command::Sts { .. } => "sts",
      Command::Stsum { .. } => "stsum",
      Command::Stdescribe => "stdescribe",
      Command::Streg { .. } | Command::DeclaredStreg { .. } => "streg",
      Command::Stcox { .. } | Command::DeclaredStcox { .. } => "stcox",
      Command::Stcif { .. } => "stcif",
      Command::Spregress { .. } => "spregress",
      Command::Lasso { .. } => "lasso",
      Command::Postlasso { .. } => "postlasso",
      Command::Ridge { .. } => "ridge",
      Command::Elasticnet { .. } => "elasticnet",
      Command::Cvlasso { .. } => "cvlasso",
      Command::Cvridge { .. } => "cvridge",
      Command::Cvelasticnet { .. } => "cvelasticnet",
      Command::Bayes { .. } => "bayes",
      Command::BayesPrefix { .. } => "bayes",
      Command::GaussianImputation { .. } => "mi",
      Command::Predict { .. } | Command::PredictEquation { .. } => "predict",
    }
  }

  pub fn effects(&self) -> &'static [CommandEffect] {
    match self {
      Command::Help { .. } => &[CommandEffect::Control],
      Command::Status => &[CommandEffect::Read],
      Command::Estimates { command } => match command {
        crate::EstimatesCommand::TableInto { .. } => &[CommandEffect::Read, CommandEffect::Write],
        crate::EstimatesCommand::Table(_) | crate::EstimatesCommand::TableCriteria(_) => {
          &[CommandEffect::Read]
        }
        _ => &[CommandEffect::Control],
      },
      Command::Exit => &[CommandEffect::Control],
      Command::Describe => &[CommandEffect::Read],
      Command::Doctor => &[CommandEffect::Read],
      Command::HetTest { .. }
      | Command::SkTest { .. }
      | Command::Condition { .. }
      | Command::Correlate { .. }
      | Command::Summarize { .. }
      | Command::SummarizeQuery { .. } => &[CommandEffect::Read],
      Command::PsMatch { .. }
      | Command::PsBalance { .. }
      | Command::XtSum { .. }
      | Command::XtDes { .. } => &[CommandEffect::Read],
      Command::RowFilter { .. } => &[CommandEffect::Read, CommandEffect::Write],
      Command::Codebook { .. } => &[CommandEffect::Read],
      Command::Datasignature => &[CommandEffect::Read],
      Command::Assert { .. } => &[CommandEffect::Read],
      Command::Generate { .. } => &[CommandEffect::Read, CommandEffect::Write],
      Command::Replace { .. } => &[CommandEffect::Read, CommandEffect::Write],
      Command::Keep { .. } => &[CommandEffect::Read, CommandEffect::Write],
      Command::Drop { .. } => &[CommandEffect::Read, CommandEffect::Write],
      Command::Missing { .. } => &[CommandEffect::Read],
      Command::Duplicates { .. } => &[CommandEffect::Read],
      Command::Isid { .. } => &[CommandEffect::Read],
      Command::Select { .. } => &[CommandEffect::Read, CommandEffect::Write],
      Command::Sort { .. } => &[CommandEffect::Read, CommandEffect::Write],
      Command::Gsort { .. } => &[CommandEffect::Read, CommandEffect::Write],
      Command::Recode { .. } => &[CommandEffect::Read, CommandEffect::Write],
      Command::Encode { .. } => &[CommandEffect::Read, CommandEffect::Write],
      Command::Decode { .. } => &[CommandEffect::Read, CommandEffect::Write],
      Command::Label { .. } => &[
        CommandEffect::Read,
        CommandEffect::Write,
        CommandEffect::Control,
      ],
      Command::Tabulate { .. } | Command::TabulateQuery { .. } => &[CommandEffect::Read],
      Command::Join { .. } => &[CommandEffect::Read, CommandEffect::Write],
      Command::Append { .. } => &[CommandEffect::Read, CommandEffect::Write],
      Command::Reshape { .. } => &[CommandEffect::Read, CommandEffect::Write],
      Command::Panel { .. } => &[CommandEffect::Control],
      Command::Stdescribe
      | Command::Stsum { .. }
      | Command::Sureg { .. }
      | Command::Reg3 { .. } => &[CommandEffect::Read],
      Command::Sts { command } => match command.action {
        crate::StsAction::Graph { .. } => &[CommandEffect::Read, CommandEffect::Plot],
        crate::StsAction::Test { .. } | crate::StsAction::List { .. } => &[CommandEffect::Read],
        crate::StsAction::Generate { .. } => &[CommandEffect::Read, CommandEffect::Write],
      },
      Command::Svyset { .. } | Command::Stset { .. } => {
        &[CommandEffect::Read, CommandEffect::Control]
      }
      Command::Svy { .. } | Command::SvyRegress { .. } | Command::SvyGlm { .. } => {
        &[CommandEffect::Read]
      }
      Command::XtData { .. } => &[CommandEffect::Read, CommandEffect::Write],
      Command::IvRegress { .. } => &[CommandEffect::Read],
      Command::XtReg { .. } => &[CommandEffect::Read],
      Command::XtAbond { .. } => &[CommandEffect::Read],
      Command::XtLogit { .. } => &[CommandEffect::Read],
      Command::Lowess { .. } | Command::Lpoly { .. } | Command::Mkspline { .. } => {
        &[CommandEffect::Read, CommandEffect::Write]
      }
      Command::Did { .. } => &[CommandEffect::Read],
      Command::DrDid { .. } => &[CommandEffect::Read],
      Command::Dml { .. } => &[CommandEffect::Read],
      Command::IvProbit { .. }
      | Command::FracReg { .. }
      | Command::EivLogit { .. }
      | Command::CfRegress { .. } => &[CommandEffect::Read],
      Command::Lincom { .. } => &[CommandEffect::Read],
      Command::Test { .. } => &[CommandEffect::Read],
      Command::Histogram { .. } => &[CommandEffect::Read, CommandEffect::Plot],
      Command::Line { .. } | Command::Scatter { .. } => &[CommandEffect::Read, CommandEffect::Plot],
      Command::QregPlot { .. } => &[CommandEffect::Read, CommandEffect::Plot],
      Command::Bar { .. } => &[CommandEffect::Read, CommandEffect::Plot],
      Command::BayesPlot { .. } => &[CommandEffect::Read, CommandEffect::Plot],
      Command::Estat {
        command:
          crate::EstatCommand {
            subcommand: crate::EstatSubcommand::GmmCompare { table_name },
          },
      } => {
        if table_name.is_some() {
          &[CommandEffect::Read, CommandEffect::Write]
        } else {
          &[CommandEffect::Read]
        }
      }
      Command::Estat { .. } => &[CommandEffect::Read, CommandEffect::Plot],
      Command::Ttest { .. } => &[CommandEffect::Read],
      Command::By { .. } => &[
        CommandEffect::Read,
        CommandEffect::Write,
        CommandEffect::Control,
        CommandEffect::Plot,
      ],
      Command::Collapse { .. } => &[CommandEffect::Read, CommandEffect::Write],
      Command::Rename { .. } => &[CommandEffect::Read, CommandEffect::Write],
      Command::Run { .. } => &[
        CommandEffect::Read,
        CommandEffect::Write,
        CommandEffect::Control,
        CommandEffect::Plot,
      ],
      Command::Set { .. } => &[CommandEffect::Control],
      Command::Save { .. } => &[CommandEffect::Read, CommandEffect::Write],
      Command::Export { .. } => &[CommandEffect::Read, CommandEffect::Write],
      Command::Use { .. } => &[CommandEffect::Read, CommandEffect::Control],
      Command::Count | Command::CountQuery { .. } => &[CommandEffect::Read],
      Command::Head { .. } => &[CommandEffect::Read],
      Command::Tail { .. } => &[CommandEffect::Read],
      Command::Sql { .. } => &[CommandEffect::Read, CommandEffect::Write],
      Command::Regress { .. } | Command::RegressQuery { .. } => &[CommandEffect::Read],
      Command::BootstrapDraws { .. } => &[CommandEffect::Read, CommandEffect::Write],
      Command::QuantileBootstrap { command } if command.draw_table.is_some() => {
        &[CommandEffect::Read, CommandEffect::Write]
      }
      Command::Ar1GeeBootstrap { command } if command.draw_table.is_some() => {
        &[CommandEffect::Read, CommandEffect::Write]
      }
      Command::ExchangeableGeeBootstrap { command } if command.draw_table.is_some() => {
        &[CommandEffect::Read, CommandEffect::Write]
      }
      Command::Bootstrap { .. }
      | Command::PoissonBootstrap { .. }
      | Command::ConditionalPoissonBootstrap { .. }
      | Command::GammaPoissonBootstrap { .. }
      | Command::NormalPoissonBootstrap { .. }
      | Command::Ar1GeeBootstrap { .. }
      | Command::PooledPivotStability { .. }
      | Command::ExchangeableGeeBootstrap { .. }
      | Command::PsMatchBootstrap { .. }
      | Command::QuantileBootstrap { .. } => &[CommandEffect::Read],
      Command::Logit { .. } => &[CommandEffect::Read],
      Command::Probit { .. } => &[CommandEffect::Read],
      Command::Mlogit { .. } => &[CommandEffect::Read],
      Command::Ologit { .. } => &[CommandEffect::Read],
      Command::Clogit { .. } | Command::Nlogit { .. } | Command::NlogitNormalizedCommon(..) => {
        &[CommandEffect::Read]
      }
      Command::Poisson { .. }
      | Command::XtPoisson { .. }
      | Command::XtGee { .. }
      | Command::XtGeeGaussianLog { .. }
      | Command::XtGeePoisson { .. } => &[CommandEffect::Read],
      Command::Nbreg { .. } => &[CommandEffect::Read],
      Command::Hurdle { .. } => &[CommandEffect::Read],
      Command::Zip { .. } => &[CommandEffect::Read],
      Command::Zinb { .. } => &[CommandEffect::Read],
      Command::Clad { .. } => &[CommandEffect::Read],
      Command::Qreg { .. } | Command::Sqreg { .. } => &[CommandEffect::Read],
      Command::MaximumScore { .. } => &[CommandEffect::Read],
      Command::Tobit { .. } => &[CommandEffect::Read],
      Command::Truncreg { .. } => &[CommandEffect::Read],
      Command::Heckman { .. } => &[CommandEffect::Read],
      Command::Nl { .. } => &[CommandEffect::Read],
      Command::Streg { .. }
      | Command::DeclaredStreg { .. }
      | Command::DeclaredStcox { .. }
      | Command::Stcox { .. }
      | Command::Stcif { .. } => &[CommandEffect::Read],
      Command::Spregress { .. } => &[CommandEffect::Read],
      Command::Lasso { .. } => &[CommandEffect::Read],
      Command::Postlasso { .. } => &[CommandEffect::Read],
      Command::Ridge { .. } => &[CommandEffect::Read],
      Command::Elasticnet { .. } => &[CommandEffect::Read],
      Command::Cvlasso { .. } => &[CommandEffect::Read, CommandEffect::Write],
      Command::Cvridge { .. } => &[CommandEffect::Read, CommandEffect::Write],
      Command::Cvelasticnet { .. } => &[CommandEffect::Read, CommandEffect::Write],
      Command::Bayes { .. } => &[CommandEffect::Read],
      Command::BayesPrefix { .. } => &[CommandEffect::Read],
      Command::GaussianImputation { .. } => &[CommandEffect::Read, CommandEffect::Write],
      Command::Predict { .. } | Command::PredictEquation { .. } => {
        &[CommandEffect::Read, CommandEffect::Write]
      }
    }
  }
}

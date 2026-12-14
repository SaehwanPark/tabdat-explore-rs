use crate::{Capability, Command, DataSource};
use std::collections::BTreeSet;

impl Command {
  /// Required capability families, not a request to eagerly initialize them.
  /// Availability and supported variants must still be checked by execution.
  pub fn requirements(&self) -> Vec<Capability> {
    use Capability::*;
    let mut required = BTreeSet::new();
    match self {
      Self::Estimates {
        command: crate::EstimatesCommand::TableInto { .. },
      } => {
        required.insert(Data);
      }
      Self::Help { .. }
      | Self::Status
      | Self::Estimates { .. }
      | Self::Exit
      | Self::Describe
      | Self::Doctor
      | Self::Set { .. } => {}
      Self::Use { source, .. } => {
        required.extend([Data, FileIo]);
        if matches!(source, DataSource::Uri(_)) {
          required.insert(Network);
        }
      }
      Self::Run { .. } => {
        required.insert(FileIo);
      }
      Self::Save { .. } | Self::Export { .. } => {
        required.extend([Data, FileIo]);
      }
      Self::Bayes { .. } => {
        required.extend([Data, Bayesian]);
      }
      Self::BayesPrefix { command } => {
        required.extend(command.command.requirements());
        required.insert(Bayesian);
      }
      Self::GaussianImputation { command } => {
        required.extend([Data, Bayesian]);
        required.insert(match command.analysis {
          crate::GaussianImputationAnalysis::Ols => LinearStatistics,
          crate::GaussianImputationAnalysis::Logit => ClassicalStatistics,
        });
      }
      Self::By { command } => {
        required.extend(command.command.requirements());
        required.insert(Data);
      }
      Self::Spregress { command } => {
        required.extend([Data, Spatial]);
        if command.weights_file.is_some() {
          required.insert(FileIo);
        }
      }
      Self::Histogram { .. } | Self::Line { .. } | Self::Scatter { .. } | Self::Bar { .. } => {
        required.extend([Data, Plotting, FileIo]);
      }
      Self::Sts { command } => {
        required.extend([Data, ClassicalStatistics]);
        if let crate::StsAction::Graph { options } = &command.action {
          required.insert(Plotting);
          if options.saving.is_some() {
            required.insert(FileIo);
          }
        }
      }
      Self::QregPlot { .. } => {
        required.extend([Data, LinearStatistics, Plotting, FileIo]);
      }
      Self::BayesPlot { .. } => {
        required.extend([Bayesian, Plotting, FileIo]);
      }
      Self::Sqreg { .. }
      | Self::Qreg { .. }
      | Self::Bootstrap { .. }
      | Self::BootstrapDraws { .. }
      | Self::QuantileBootstrap { .. }
      | Self::Regress { .. }
      | Self::RegressQuery { .. }
      | Self::Lincom { .. }
      | Self::Test { .. }
      | Self::Ttest { .. } => {
        required.extend([Data, LinearStatistics]);
      }
      Self::IvRegress { .. }
      | Self::MaximumScore { .. }
      | Self::PoissonBootstrap { .. }
      | Self::ConditionalPoissonBootstrap { .. }
      | Self::GammaPoissonBootstrap { .. }
      | Self::NormalPoissonBootstrap { .. }
      | Self::Ar1GeeBootstrap { .. }
      | Self::PooledPivotStability { .. }
      | Self::ExchangeableGeeBootstrap { .. }
      | Self::PsMatchBootstrap { .. }
      | Self::XtReg { .. }
      | Self::XtAbond { .. }
      | Self::XtLogit { .. }
      | Self::Lowess { .. }
      | Self::Svy { .. }
      | Self::SvyRegress { .. }
      | Self::SvyGlm { .. }
      | Self::Sureg { .. }
      | Self::Reg3 { .. }
      | Self::Lpoly { .. }
      | Self::Mkspline { .. }
      | Self::Did { .. }
      | Self::DrDid { .. }
      | Self::Dml { .. }
      | Self::FracReg { .. }
      | Self::EivLogit { .. }
      | Self::IvProbit { .. }
      | Self::CfRegress { .. }
      | Self::Logit { .. }
      | Self::Probit { .. }
      | Self::Mlogit { .. }
      | Self::Ologit { .. }
      | Self::Clogit { .. }
      | Self::Nlogit { .. }
      | Self::NlogitNormalizedCommon(..)
      | Self::Poisson { .. }
      | Self::XtPoisson { .. }
      | Self::XtGee { .. }
      | Self::XtGeeGaussianLog { .. }
      | Self::XtGeePoisson { .. }
      | Self::Nbreg { .. }
      | Self::Hurdle { .. }
      | Self::Zip { .. }
      | Self::Zinb { .. }
      | Self::Clad { .. }
      | Self::Tobit { .. }
      | Self::Truncreg { .. }
      | Self::Heckman { .. }
      | Self::Nl { .. }
      | Self::Streg { .. }
      | Self::DeclaredStcox { .. }
      | Self::DeclaredStreg { .. }
      | Self::Stsum { .. }
      | Self::Stdescribe
      | Self::Stcox { .. }
      | Self::Stcif { .. }
      | Self::Lasso { .. }
      | Self::Postlasso { .. }
      | Self::Ridge { .. }
      | Self::Elasticnet { .. } => {
        required.extend([Data, ClassicalStatistics]);
      }
      Self::Cvlasso { .. } | Self::Cvridge { .. } | Self::Cvelasticnet { .. } => {
        required.extend([Data, ClassicalStatistics, FileIo]);
      }
      Self::Predict { command } | Self::PredictEquation { command, .. }
        if command.kind == crate::PredictKind::PosteriorPredictive =>
      {
        required.extend([Data, Bayesian]);
        if command.saving.is_some() {
          required.insert(FileIo);
        }
      }
      Self::Estat { command } if command.subcommand == crate::EstatSubcommand::Bayes => {
        required.extend([Data, Bayesian]);
      }
      // Other post-estimation requirements depend on the fitted family at dispatch.
      Self::Predict { .. } | Self::PredictEquation { .. } | Self::Estat { .. } => {
        required.insert(Data);
      }
      Self::HetTest { .. }
      | Self::SkTest { .. }
      | Self::Condition { .. }
      | Self::Correlate { .. }
      | Self::Summarize { .. }
      | Self::SummarizeQuery { .. }
      | Self::RowFilter { .. }
      | Self::Datasignature
      | Self::Codebook { .. }
      | Self::Missing { .. }
      | Self::Duplicates { .. }
      | Self::Isid { .. }
      | Self::Assert { .. }
      | Self::Generate { .. }
      | Self::Replace { .. }
      | Self::Keep { .. }
      | Self::Drop { .. }
      | Self::Select { .. }
      | Self::Sort { .. }
      | Self::Gsort { .. }
      | Self::Recode { .. }
      | Self::Encode { .. }
      | Self::Decode { .. }
      | Self::Label { .. }
      | Self::Tabulate { .. }
      | Self::TabulateQuery { .. }
      | Self::Join { .. }
      | Self::Append { .. }
      | Self::Reshape { .. }
      | Self::Panel { .. }
      | Self::Stset { .. }
      | Self::Svyset { .. }
      | Self::XtData { .. }
      | Self::PsBalance { .. }
      | Self::PsMatch { .. }
      | Self::XtSum { .. }
      | Self::XtDes { .. }
      | Self::Collapse { .. }
      | Self::Rename { .. }
      | Self::Count
      | Self::CountQuery { .. }
      | Self::Head { .. }
      | Self::Tail { .. }
      | Self::Sql { .. } => {
        required.insert(Data);
      }
    }
    required.into_iter().collect()
  }
}

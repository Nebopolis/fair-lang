//! Command-line interface for the standalone `fair` language tool.

use std::num::{NonZeroU64, NonZeroUsize};
use std::path::PathBuf;

use clap::{Args, Parser, Subcommand};

/// Standalone tool for the compact `.fair` design language: format, check, and inspect designs.
///
/// A command exits 2 when the folder it is given holds no design.
#[derive(Parser)]
#[command(name = "fair", version, arg_required_else_help = true)]
pub(crate) struct Cli {
    #[command(subcommand)]
    pub(crate) command: Command,
}

/// Where `fair view` reads a command's rendered output: `-` for standard input, or a file path.
#[derive(Clone, Debug)]
pub(crate) enum OutputFrom {
    /// Standard input.
    Stdin,
    /// File path on disk.
    File(PathBuf),
}

impl std::str::FromStr for OutputFrom {
    type Err = std::convert::Infallible;

    fn from_str(written: &str) -> Result<OutputFrom, Self::Err> {
        Ok(if written == "-" {
            OutputFrom::Stdin
        } else {
            OutputFrom::File(PathBuf::from(written))
        })
    }
}

impl OutputFrom {
    /// Reads the command's output whole as text.
    ///
    /// # Errors
    /// When the source cannot be read, is missing, or is not UTF-8 text.
    pub(crate) fn read(&self) -> std::io::Result<fair_lang::CommandOutput> {
        match self {
            OutputFrom::Stdin => {
                fair_os::Stdin::read::<fair_lang::CommandOutput>()?.map_err(std::io::Error::other)
            }
            OutputFrom::File(path) => fair_os::Disk::read::<fair_lang::CommandOutput>(path)?
                .present()
                .map_err(std::io::Error::other)?
                .ok_or_else(|| {
                    std::io::Error::new(
                        std::io::ErrorKind::NotFound,
                        format!("{} is not there", path.display()),
                    )
                }),
        }
    }
}

/// What `fair check` is given.
#[derive(Args)]
pub(crate) struct CheckArgs {
    /// The design folder to check.
    #[arg(default_value = "design")]
    pub(crate) dir: PathBuf,
    /// Optional node or folder path to scope findings to (`.` for the design root).
    pub(crate) scope: Option<String>,
    #[command(flatten)]
    pub(crate) printed: PrintedArgs,
    /// Ask every goal, whatever an earlier check showed, and keep nothing.
    #[arg(long)]
    pub(crate) fresh: bool,
    /// Ask one part of the goals, such as `1/4` for the first of four, and keep nothing. The
    /// design passes its check where each of the four passes.
    #[arg(long, value_name = "NTH/COUNT", conflicts_with_all = ["scope", "unanswered"])]
    pub(crate) part: Option<fair_lang::CheckPart>,
    /// Per-goal solver work budget override (default 20000000). A check with limits of its own asks every goal and keeps nothing.
    #[arg(long)]
    pub(crate) work_limit: Option<NonZeroU64>,
    /// Per-start progress timeline point budget override (default 2048).
    #[arg(long)]
    pub(crate) timeline_limit: Option<NonZeroUsize>,
    /// Reject unregistered `deliver.<kind>` declarations instead of checking them as open placeholders.
    #[arg(long)]
    pub(crate) strict_deliverables: bool,
    #[command(flatten)]
    pub(crate) outside: OutsideArgs,
}

/// How `fair check` prints what it found.
#[derive(Args)]
pub(crate) struct PrintedArgs {
    /// Print findings as JSON.
    #[arg(long, conflicts_with = "outside")]
    pub(crate) json: bool,
    /// List each function with no body for which no answer is shown to meet all that is stated of it, with the reason.
    #[arg(long, conflicts_with_all = ["json", "scope", "work_limit", "timeline_limit"])]
    pub(crate) unanswered: bool,
}

/// What outside the design `fair check` compares it with.
#[derive(Args)]
#[command(group = clap::ArgGroup::new("outside")
    .args(["traces", "probes", "probes_dir", "write_probes"])
    .multiple(true))]
pub(crate) struct OutsideArgs {
    /// Compare each step of a `# fair-trace 1` JSONL trace file with the design's state machines.
    #[arg(long, value_name = "FILE")]
    pub(crate) traces: Option<PathBuf>,
    /// Run real-world TOML probes (defaults to `<dir>/../verify/probes`).
    #[arg(long)]
    pub(crate) probes: bool,
    /// Directory of `*.toml` probe specs to run (implies `--probes`).
    #[arg(long, value_name = "DIR")]
    pub(crate) probes_dir: Option<PathBuf>,
    /// Carry probe observations back into `<dir>/meta/probes.tsv` and `<dir>/meta/sizes.tsv` (implies `--probes`).
    #[arg(long)]
    pub(crate) write_probes: bool,
    /// Fail when `--traces` or `--probes`, one of which it needs, leaves any observed machine or
    /// node uncovered. A probe that did not run covers nothing.
    #[arg(long, requires = "outside")]
    pub(crate) require_coverage: bool,
}

/// Top-level subcommands of `fair`.
#[derive(Subcommand)]
pub(crate) enum Command {
    /// Check a `.fair` design folder for syntax, name, type, flow, cost, and proof findings, and
    /// compare it with recorded runs and probes where an option asks for it.
    ///
    /// Exits 0 when there are no errors or warnings (informational notes do not fail),
    /// 1 when errors or warnings are found, and 2 when the design cannot be loaded.
    ///
    /// What departs from the design is printed after the findings and is none of them: the code,
    /// the world or the design may be what is wrong. It exits 1 then too, and 2 when there is
    /// nothing to compare: no state machine or no event for `--traces`, or no probe for `--probes`.
    ///
    /// What a check shows is kept in the user's cache folder. A later check of the same design, in
    /// any folder, asks what a change since reaches and what did not hold.
    Check(CheckArgs),
    /// Format every `.fair` file in a design folder and mint `meta/ids.tsv` keys.
    ///
    /// Writes nothing while any file has a parse error.
    Fmt {
        /// The design folder to format.
        #[arg(default_value = "design")]
        dir: PathBuf,
        /// Write nothing, print files that would change, and exit non-zero if any would change or the folder holds no design.
        #[arg(long)]
        check: bool,
    },
    /// Write example runs of a design's state machines: `# fair-trace 1` traces that together take
    /// each transition.
    ///
    /// Exits 1 when no run is found to take some transition, which it names, and 2 when the design
    /// has an error or no state machine.
    WriteTraces {
        /// The design folder.
        dir: PathBuf,
        /// The file to write.
        out: PathBuf,
    },
    /// Print the deterministic derived surface view of a design folder.
    Surface {
        /// The design folder.
        #[arg(default_value = "design")]
        dir: PathBuf,
    },
    /// Print every question the checks ask of a design as JSON an outside prover reads.
    Questions {
        /// The design folder.
        #[arg(default_value = "design")]
        dir: PathBuf,
        /// Print instead questions whose answer is yes: that up to this many calls of each
        /// function give what evaluation gives. A prover that says no reads a form wrong.
        #[arg(long, value_name = "CALLS")]
        known: Option<usize>,
        /// Call std's functions too.
        #[arg(long, requires = "known")]
        std: bool,
        /// Print instead the laws of std a question may be given, and std's other statements
        /// that `lean/` proves.
        #[arg(long, conflicts_with_all = ["known", "judged"])]
        laws: bool,
        /// Print with each question what the checker decides of it.
        #[arg(long, conflicts_with = "known")]
        judged: bool,
    },
    /// Print the statement set of a design folder and counts by kind.
    Obligations {
        /// The design folder.
        #[arg(default_value = "design")]
        dir: PathBuf,
    },
    /// Audit rules, assumptions, failed proofs, and machines in a design folder.
    Audit {
        /// The design folder.
        #[arg(default_value = "design")]
        dir: PathBuf,
    },
    /// Say which changed nodes still say what they said before a change.
    Same {
        /// The design folder.
        #[arg(default_value = "design")]
        dir: PathBuf,
        /// The design folder before the change.
        #[arg(long)]
        base: PathBuf,
    },
    /// Make each small change of a design in turn, and list the changes no goal of its check notices.
    ///
    /// A change drops a condition, a negation, a guard or a list of calls, or puts another
    /// operator, quantifier, truth, number or answer in the place of one. Exits 2 when the scope
    /// holds nothing that can change.
    Poke {
        /// The design folder.
        #[arg(default_value = "design")]
        dir: PathBuf,
        /// The folder or node to change (`.` for the design root).
        scope: Option<String>,
    },
    /// Read a design from its entrypoints down, one layer at a time.
    ///
    /// A folder prints its nodes by layer: first those that no other reads, then what each layer
    /// reads. A node prints its lines, the rules it is held to, what it trusts, and what to open
    /// next.
    Walk {
        /// The design folder.
        #[arg(default_value = "design")]
        dir: PathBuf,
        /// The folder or node to read (`.` for the design root).
        scope: Option<String>,
    },
    /// Print a design as one JSON value, for a program that shows it.
    ///
    /// It holds the text of each file with what each name in it stands for, each node with what it
    /// reads and where each rule stands, each machine, finding and open item, and what the design
    /// delivers.
    Map {
        /// The design folder.
        #[arg(default_value = "design")]
        dir: PathBuf,
        /// Ask no goal, so that a large design prints at once and no rule has a standing.
        #[arg(long)]
        unproved: bool,
    },
    /// Write a copy of a design that explains nothing: opaque names, other letters in each text, and no comment.
    ///
    /// Prints what each name of the copy stands for. Exits 2 when the folder to write holds anything.
    Blind {
        /// The design folder.
        dir: PathBuf,
        /// The folder to write the copy into, a new or an empty one.
        out: PathBuf,
    },
    /// Compare a command's rendered output against a declared view layout.
    View {
        /// The view node name or path.
        view: fair_lang::NodeName,
        /// The command output file, or `-` for standard input.
        output: OutputFrom,
        /// The design folder.
        #[arg(long, default_value = "design")]
        dir: PathBuf,
    },
    /// Print the language reference index, `grammar`, `kinds`, `std`, or `std.<module>`.
    Reference {
        /// Optional reference topic.
        topic: Option<fair_lang::TopicWord>,
    },
    /// List commands weighed by `cost.budget`, costliest first.
    Costs {
        /// The design folder.
        #[arg(default_value = "design")]
        dir: PathBuf,
        /// Optional region (folder or node) to filter budgeted commands.
        region: Option<String>,
        /// Print costs as JSON.
        #[arg(long)]
        json: bool,
    },
    /// Show a node as written, with its attributes in effect.
    Show {
        /// The node name, qualified path, or key.
        node: fair_lang::NodeName,
        /// The design folder.
        #[arg(long, default_value = "design")]
        dir: PathBuf,
    },
    /// List every reference to a node across the design.
    Refs {
        /// The node name, qualified path, or key.
        node: fair_lang::NodeName,
        /// The design folder.
        #[arg(long, default_value = "design")]
        dir: PathBuf,
    },
    /// Show the exported interface of one or more design folders.
    Interface {
        /// Folder paths (`.` for the design root).
        folders: Vec<String>,
        /// Render prose and labels as the folder interface view instead of head lines.
        #[arg(long)]
        view: bool,
        /// The design folder.
        #[arg(long, default_value = "design")]
        dir: PathBuf,
    },
    /// List the ops a component's flows grant it to call.
    Grants {
        /// The component name or path.
        component: fair_lang::NodeName,
        /// The design folder.
        #[arg(long, default_value = "design")]
        dir: PathBuf,
    },
    /// Report structural shape counts and token totals for a design or region.
    Shape {
        /// The design folder.
        #[arg(default_value = "design")]
        dir: PathBuf,
        /// Optional region (folder or node).
        region: Option<String>,
        /// List nodes in one shape bucket (`off_path` or `unreferenced`).
        #[arg(long)]
        list: Option<fair_lang::Listed>,
    },
    /// Report expressions left without a type.
    Untyped {
        /// The design folder.
        #[arg(default_value = "design")]
        dir: PathBuf,
        /// List each untyped expression instead of counts by error code.
        #[arg(long)]
        list: bool,
    },
    /// List what the design leaves open, most depended-on first.
    Open {
        /// The design folder.
        #[arg(default_value = "design")]
        dir: PathBuf,
    },
    /// Explain what the prover found for a rule.
    Explain {
        /// The rule name, qualified path, or key.
        rule: fair_lang::NodeName,
        /// The design folder.
        #[arg(long, default_value = "design")]
        dir: PathBuf,
        /// Per-goal solver work budget override.
        #[arg(long)]
        work_limit: Option<NonZeroU64>,
        /// Per-start progress timeline point budget override.
        #[arg(long)]
        timeline_limit: Option<NonZeroUsize>,
    },
    /// Profile prover work, passes, theories, and timeline points.
    Profile {
        /// Optional substring filter on file location or enclosing node path.
        filter: Option<String>,
        /// The design folder.
        #[arg(long, default_value = "design")]
        dir: PathBuf,
        /// Maximum number of ranked goals to display (ignored with `--all`).
        #[arg(long, default_value_t = 20)]
        top: usize,
        /// Print every matched goal instead of only the top N.
        #[arg(long)]
        all: bool,
        /// Show only undecided or faulted goals.
        #[arg(long)]
        undecided: bool,
        /// Show detailed traces for goals taking at least this many milliseconds.
        #[arg(long, default_value_t = 0)]
        min_ms: u64,
        /// Per-goal solver work budget override.
        #[arg(long)]
        work_limit: Option<NonZeroU64>,
        /// Per-start progress timeline point budget override.
        #[arg(long)]
        timeline_limit: Option<NonZeroUsize>,
    },
    /// Render one or more nodes, optionally annotated with marks and attributes.
    Render {
        /// Node names, qualified paths, or keys.
        nodes: Vec<fair_lang::NodeName>,
        /// Include marks and effective attributes above each node.
        #[arg(long)]
        annotated: bool,
        /// The design folder.
        #[arg(long, default_value = "design")]
        dir: PathBuf,
    },
    /// Print the version of `fair` and the supported `.fair` language version.
    Version,
}

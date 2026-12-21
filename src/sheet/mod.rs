//! A timeline written before, worked on as a table: read into memory, narrowed, marked by
//! the analyst, summed up, handed to agentc00pr. The window (`--ui`) and the table
//! operations of the command line (`--filter-out`, `--mark`, `--folders-out`,
//! `--density-out`, `--findings-out`, `--to-agentc00pr`) are built on these same pieces, so
//! what one does the other does too. None of it needs the window: it is in every build.

pub mod adopt;
pub mod agentlink;
pub mod filter;
pub mod hunttable;
pub mod kepttable;
pub mod machine;
pub mod marks;
pub mod ops;
pub mod records;
pub mod remember;
pub mod statefile;
pub mod summary;
pub mod table;

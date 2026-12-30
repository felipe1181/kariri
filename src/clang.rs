//! What to ask of `clang`, which turns LLVM text into an executable.

/// Why a program is compiled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Goal {
    /// To run it now, so what matters is to start soon.
    Run,
    /// To keep it, so what matters is how fast it runs.
    Build,
}

impl Goal {
    /// The command that has this goal.
    pub fn command(self) -> &'static str {
        match self {
            Self::Run => "run",
            Self::Build => "build",
        }
    }

    fn optimizations(self) -> &'static str {
        match self {
            Self::Run => "-O1",
            Self::Build => "-O3",
        }
    }
}

/// The arguments that create `output` from the program and the runtime.
/// `libraries` are those of the system that the runtime needs, as `rustc`
/// lists them.
pub fn arguments(
    goal: Goal,
    program: &str,
    runtime: &str,
    output: &str,
    libraries: &str,
) -> Vec<String> {
    let mut arguments: Vec<String> = [
        goal.optimizations(),
        // The text does not say for which machine it is: it is for this one.
        "-Wno-override-module",
        program,
        runtime,
        "-o",
        output,
    ]
    .map(str::to_string)
    .to_vec();
    arguments.extend(libraries.split_whitespace().filter_map(library));
    arguments
}

/// Windows names its libraries in another way, such as `kernel32.lib`, and the
/// option for the C library is already what `clang` does.
fn library(name: &str) -> Option<String> {
    if name.starts_with("/defaultlib") {
        return None;
    }
    let windows = name.strip_suffix(".lib");
    Some(windows.map_or(name.to_string(), |name| format!("-l{name}")))
}

/// How to install `clang` on a system, by the name Rust gives to it.
pub fn how_to_install(system: &str) -> &'static str {
    match system {
        "macos" => "install it with `xcode-select --install`",
        "windows" => "install it with `winget install LLVM.LLVM` and open a new terminal",
        _ => "install the package `clang` of your system, as in `apt install clang`",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn libraries_have_the_form_of_clang() {
        let libraries = "-lm kernel32.lib /defaultlib:libcmt";
        let found = arguments(Goal::Run, "a.ll", "r.a", "out", libraries);
        let expected = "-O1 -Wno-override-module a.ll r.a -o out -lm -lkernel32";
        assert_eq!(found.join(" "), expected);
    }

    #[test]
    fn only_a_program_to_keep_has_every_optimization() {
        let level = |goal| arguments(goal, "a.ll", "r.a", "out", "").swap_remove(0);
        assert_eq!(level(Goal::Run), "-O1");
        assert_eq!(level(Goal::Build), "-O3");
    }

    #[test]
    fn each_system_has_its_own_way_to_install() {
        assert!(how_to_install("macos").contains("xcode-select"));
        assert!(how_to_install("windows").contains("winget"));
        assert!(how_to_install("linux").contains("apt install clang"));
    }
}

# fair-lang

With fair-lang you write down what a program must do, in small text files that end in `.fair`. You can do this before the code exists or beside it. A folder of these files is called a design. The command `fair` reads a design and looks for mistakes, such as a function that breaks a rule, an event that the program does not handle in some state, or a query that reads far more than it needs. For a broken rule, it shows you values that break it. `fair` can also compare a design with a log of what a running program did, whatever language that program is written in.

## A mistake it finds

A shop refunds payments, in full or in parts. This design describes the refund, with a mistake that is easy to make in real code:

```fair
# fair 1.0
type cents = int where self ≥ 0
record payment { paid: cents, refunded: cents } where refunded ≤ paid

fn refundable(p: payment) → cents = p.paid - p.refunded
fn refund(p: payment, asked: cents) → payment = (
  match asked ≤ p.paid | true → payment { ...p, refunded = p.refunded + asked } | false → p
)
  rule never_more_than_was_paid must then result.refunded ≤ p.paid
  rule never_takes_a_refund_back must then p.refunded ≤ result.refunded
```

The function `refund` takes a payment and the amount asked for, and gives the payment after the refund. `match` picks a case, and `...p` copies the fields that do not change. `where` limits the values a type allows, so no `payment` can have more refunded than paid. The two `rule` lines say what must hold for every payment and every amount, and `result` is the payment that the function gives.

`fair check` finds a payment for which the first rule does not hold. On this page, `...` below a command's output stands for lines that are left out:

```text
error[steps.breaks] refund.fair:9 refund.never_more_than_was_paid: refund breaks it for refund.p = payment { payment.paid = 1, payment.refunded = 1 }, refund.asked = 1, where it gives payment { payment.paid = 1, payment.refunded = 2 }
...
```

In this example, a customer paid 1 cent and already has it back. They ask for 1 cent more, and the function gives it to them. It compares the amount with what was paid and forgets the earlier refund. `fair` found these values itself.

## Try it in five minutes

You need only the `fair` program. [Install it](#install) and come back here. Check that it runs:

```bash
fair version
```

```text
fair 1.0.0 (language 1.0)
```

1. Start in an empty folder. Make a folder `refund` with a folder `design` in it, then go into `refund`:

   ```bash
   mkdir -p refund/design
   cd refund
   ```

2. Save the design above as `design/refund.fair`. Copy the text instead of typing it, because the symbols `≤`, `≥` and `→` are part of the language.

3. Format the design:

   ```bash
   fair fmt
   ```

   This puts the file in its standard form, which yours already has. It also gives each part of the design a short id and stores the ids in the folder `design/meta`. The release prints nothing here. Run `fair fmt` after each change to a design, because `fair check` reports an error for a part without an id.

4. Check the design:

   ```bash
   fair check
   ```

   ```text
   error[steps.breaks] refund.fair:9 refund.never_more_than_was_paid: refund breaks it for refund.p = payment { payment.paid = 1, payment.refunded = 1 }, refund.asked = 1, where it gives payment { payment.paid = 1, payment.refunded = 2 }
   error[types.refinement] refund.fair:7 refund: payment { payment.paid = 1, payment.refunded = 2 } where refund.asked = 1 breaks the refinement payment states, which every payment asks
   ...
   ```

   The first error is the one shown above. The second comes from the same mistake. It says that the result is not a valid `payment`, because line 3 allows no `refunded` above `paid`. The command exits with code 1.

5. Repair the function. On line 7 of `design/refund.fair`, replace `p.paid` with `refundable(p)`, the amount that is left to refund:

   ```fair
     match asked ≤ refundable(p) | true → payment { ...p, refunded = p.refunded + asked } | false → p
   ```

6. Run `fair fmt` and `fair check` again. The output of `fair check` now starts with `summary: 0 errors, 0 warnings`, and the command exits with code 0. Both rules hold for every payment and every amount, not only for the values that somebody tried.

[Getting started](docs/getting-started.md) explains each line of this design and adds a state machine.

## Install

| Your computer | Ways to install `fair` |
|---|---|
| Linux on x86_64 | [A release](#from-a-release) or [the source](#from-source) |
| macOS on Apple silicon | [A release](#from-a-release) or [the source](#from-source) |
| Any other | [The source](#from-source) |

If you use Claude Code, you can also add [the plugin](#as-a-claude-code-plugin) on any of these systems.

> [!NOTE]
> The release v1.0.0 is enough for this page. Building from source gives you every command that the documentation describes, also `questions`, `same`, `poke`, `walk`, `blind`, `write-traces` and the options `--traces` and `--probes` of `check`, which the release does not have.

### From a release

The [releases page](https://github.com/Nebopolis/fair-lang/releases) has an archive for each of the two platforms, and a file with its checksum. The commands below download both files into the current folder, check the archive against its checksum, and put `fair` into `~/.local/bin`. If the checksum command does not print `OK`, stop there and do not unpack the archive.

On Linux, use these commands. The program needs glibc 2.39 or later, which Ubuntu 24.04 has. On an older system, build from source.

```bash
VERSION=v1.0.0
TARGET=x86_64-unknown-linux-gnu
BASE="https://github.com/Nebopolis/fair-lang/releases/download/${VERSION}"
curl -fsSLO "${BASE}/fair-${VERSION}-${TARGET}.tar.gz"
curl -fsSLO "${BASE}/fair-${VERSION}-${TARGET}.tar.gz.sha256"
sha256sum -c "fair-${VERSION}-${TARGET}.tar.gz.sha256"
tar -xzf "fair-${VERSION}-${TARGET}.tar.gz"
install -Dm755 "fair-${VERSION}-${TARGET}/fair" "${HOME}/.local/bin/fair"
```

On macOS, use these commands. The last one clears the quarantine flag, because macOS can block an unsigned program that has it.

```bash
VERSION=v1.0.0
TARGET=aarch64-apple-darwin
BASE="https://github.com/Nebopolis/fair-lang/releases/download/${VERSION}"
curl -fsSLO "${BASE}/fair-${VERSION}-${TARGET}.tar.gz"
curl -fsSLO "${BASE}/fair-${VERSION}-${TARGET}.tar.gz.sha256"
shasum -a 256 -c "fair-${VERSION}-${TARGET}.tar.gz.sha256"
tar -xzf "fair-${VERSION}-${TARGET}.tar.gz"
mkdir -p "${HOME}/.local/bin"
cp "fair-${VERSION}-${TARGET}/fair" "${HOME}/.local/bin/fair"
chmod +x "${HOME}/.local/bin/fair"
xattr -d com.apple.quarantine "${HOME}/.local/bin/fair" 2>/dev/null || true
```

Make sure that `~/.local/bin` is on your `PATH`, then run `fair version`.

### From source

You need Rust 1.98 or later and a C compiler, which Rust uses to link the program. On Linux, `gcc` or `clang` will do. On macOS, install the Xcode Command Line Tools.

This command builds the newest code and puts `fair` into `~/.cargo/bin`, which must be on your `PATH`:

```bash
cargo install --locked --git https://github.com/Nebopolis/fair-lang fair-cli
```

If you have a checkout of the repository, run this at its top instead:

```bash
cargo install --locked --path crates/fair-cli
```

### As a Claude Code plugin

The plugin adds the skill `fair-compact`. Claude Code uses it to write, format and check designs. The plugin does not install the `fair` program, so install that too.

```bash
claude plugin marketplace add Nebopolis/fair-lang
claude plugin install fair-lang@fair-lang
```

To update the plugin:

```bash
claude plugin marketplace update fair-lang
claude plugin update fair-lang@fair-lang
```

## Find the page for your goal

| You want to | Read |
|---|---|
| Write and check a first design, step by step | [Getting started](docs/getting-started.md) |
| Learn from worked examples | [Worked examples](docs/examples.md) |
| Look up a command | [Using the `fair` command](docs/usage.md) |
| Run the checks in CI, or compare a program with its design | [Put fair into something else](docs/integration.md) |
| Call the checker from Rust | [Rust API reference](docs/api.md) |
| Change the code of fair-lang | [Architecture](docs/architecture.md) |
| Look up the syntax of the language | [Language reference](crates/language/fair-lang/LANGUAGE.md) |

In your terminal, `fair reference` lists the topics of a built-in reference. Add a topic to read it, such as `fair reference grammar`.

## License

Dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.

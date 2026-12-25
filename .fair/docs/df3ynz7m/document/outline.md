## Find the page for your goal

```fair
pub enum Page =
| readme
| getting_started
| usage
| api
| integration
| examples
| architecture
| language_reference
```
```fair
pub enum Goal =
| find_out_what_it_is
| check_a_first_design
| look_up_a_command
| call_the_library
| put_it_in_ci_or_a_program
| learn_from_a_worked_example
| change_the_code
| look_up_a_form_of_the_language
```
```fair
pub fn page_for(goal: Goal) → Page
  | find_out_what_it_is → Page.readme
  | check_a_first_design → Page.getting_started
  | look_up_a_command → Page.usage
  | call_the_library → Page.api
  | put_it_in_ci_or_a_program → Page.integration
  | learn_from_a_worked_example → Page.examples
  | change_the_code → Page.architecture
  | look_up_a_form_of_the_language → Page.language_reference
```
```fair
rule r_each_goal_has_a_page_of_its_own must then ∀ a, b ∈ Goal · page_for(a) = page_for(b) ⇒ a = b
```

## Install

```fair
pub enum InstallWay = release_archive | cargo_install | local_checkout | claude_code_plugin
```
```fair
pub enum Platform = linux_x86_64 | macos_arm64 | other
```
```fair
pub fn ways_on(platform: Platform) → set[InstallWay]
  | linux_x86_64 → {
      InstallWay.release_archive,
      InstallWay.cargo_install,
      InstallWay.local_checkout,
      InstallWay.claude_code_plugin
    }
  | macos_arm64 → {
      InstallWay.release_archive,
      InstallWay.cargo_install,
      InstallWay.local_checkout,
      InstallWay.claude_code_plugin
    }
  | other → { InstallWay.cargo_install, InstallWay.local_checkout, InstallWay.claude_code_plugin }
```
```fair
rule r_you_can_always_build_from_source must then (
  ∀ p ∈ Platform · InstallWay.cargo_install ∈ ways_on(p)
)
```


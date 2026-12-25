## Choose an example

```fair
pub enum Example = refund | door | login | statement | notes | todo
```
```fair
pub enum Lesson =
| a_value_that_cannot_be_wrong
| a_machine_and_its_traces
| an_answer_within_a_time
| a_read_that_stays_small
| what_is_open_and_who_may_call_what
| a_whole_small_project
```
```fair
pub fn lesson_of(example: Example) → Lesson
  | refund → Lesson.a_value_that_cannot_be_wrong
  | door → Lesson.a_machine_and_its_traces
  | login → Lesson.an_answer_within_a_time
  | statement → Lesson.a_read_that_stays_small
  | notes → Lesson.what_is_open_and_who_may_call_what
  | todo → Lesson.a_whole_small_project
```
```fair
rule r_each_example_teaches_a_thing_of_its_own must then (
  ∀ a, b ∈ Example · lesson_of(a) = lesson_of(b) ⇒ a = b
)
```


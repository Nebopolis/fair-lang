import Lean.Data.Json
import FairCore.Syntax
/-!
Reads what `fair questions` writes. A form it does not know is an error, so
nothing is read as something else.
-/

namespace FairCore
open Lean (Json)

abbrev R := Except String

def str (j : Json) (k : String) : R String := do (← j.getObjVal? k).getStr?
def flag (j : Json) (k : String) : R Bool := do (← j.getObjVal? k).getBool?
def natOf (j : Json) (k : String) : R Nat := do (← j.getObjVal? k).getNat?
def arr (j : Json) (k : String) : R (List Json) := do return (← (← j.getObjVal? k).getArr?).toList
def kind (j : Json) : R String := str j "k"
def strs (j : Json) (k : String) : R (List String) := do (← arr j k).mapM Json.getStr?

/-- A number written `n` or `n/d`. -/
def ratOf (s : String) : R Rat :=
  match s.splitOn "/" with
  | [n] => match n.toInt? with
    | some n => return n
    | none => throw s!"no number is {s}"
  | [n, d] => match n.toInt?, d.toNat? with
    | some n, some d => return mkRat n d
    | _, _ => throw s!"no number is {s}"
  | _ => throw s!"no number is {s}"

partial def tyOf (j : Json) : R Ty := do
  let sub k := do tyOf (← j.getObjVal? k)
  match ← kind j with
  | "truth" => return .truth
  | "int" => return .int
  | "ratio" => return .ratio
  | "text" => return .text
  | "list" => return .list (← sub "of")
  | "set" => return .set (← sub "of")
  | "map" => return .map (← sub "key") (← sub "held")
  | "data" => return .data (← str j "family") (← (← arr j "args").mapM tyOf)
  | "opaque" => return .opaque (← str j "name")
  | other => throw s!"no sort is {other}"

def primOf : String → R Prim
  | "not" => return .not
  | "and" => return .and
  | "or" => return .or
  | "implies" => return .implies
  | "iff" => return .iff
  | "eq" => return .eq
  | "lt" => return .lt
  | "le" => return .le
  | "add" => return .add
  | "sub" => return .sub
  | "mul" => return .mul
  | "div" => return .div
  | "neg" => return .neg
  | "abs" => return .abs
  | "whole_part" => return .wholePart
  | "union" => return .union
  | "inter" => return .inter
  | "without" => return .without
  | "subset" => return .subset
  | "member" => return .member
  | "concat" => return .concat
  | "list" => return .list
  | "set" => return .set
  | "map" => return .map
  | "range" => return .range
  | "length" => return .length
  | "first" => return .first
  | "index" => return .index
  | "take" => return .take
  | "drop" => return .drop
  | "nth" => return .nth
  | "insert_at" => return .insertAt
  | "replace_at" => return .replaceAt
  | "flatten" => return .flatten
  | "zip" => return .zip
  | "median" => return .median
  | "lookup" => return .lookup
  | "keys" => return .keys
  | "values" => return .values
  | "entries" => return .entries
  | "set_of" => return .setOf
  | "dedupe" => return .dedupe
  | "ordered_union" => return .orderedUnion
  | "union_all" => return .unionAll
  | "split_once" => return .splitOnce
  | "split" => return .split
  | "starts_with" => return .startsWith
  | "ends_with" => return .endsWith
  | "contains" => return .contains
  | "lines" => return .lines
  | "split_lines" => return .splitLines
  | "trim" => return .trim
  | "trim_end" => return .trimEnd
  | "paragraphs" => return .paragraphs
  | "head" => return .head
  | "tail" => return .tail
  | "lower" => return .lower
  | "words" => return .words
  | "chars" => return .chars
  | "decimal" => return .decimal
  | "parse_decimal" => return .parseDecimal
  | "under" => return .under
  | "path_text" => return .pathText
  | "absolute" => return .absolute
  | "plain" => return .plain
  | "parent" => return .parent
  | "extension" => return .extension
  | "base_name" => return .baseName
  | "stem" => return .stem
  | "join_path" => return .joinPath
  | other => throw s!"no operation is {other}"

def aggOf : String → R Agg
  | "every" => return .every
  | "some" => return .some
  | "count" => return .count
  | "sum" => return .sum
  | "list" => return .list
  | "set" => return .set
  | "least" => return .least
  | "greatest" => return .greatest
  | "first" => return .first
  | "last" => return .last
  | other => throw s!"no loop is {other}"

def named (j : Json) : R Named := do return (← str j "name", ← tyOf (← j.getObjVal? "sort"))
def nameds (j : Json) (k : String) : R (List Named) := do (← arr j k).mapM named

mutual
partial def termOf (j : Json) : R Term := do
  let sub k := do termOf (← j.getObjVal? k)
  let each k := do (← arr j k).mapM termOf
  let arm : R (Nat × String) := do
    let a ← j.getObjVal? "arm"
    return (← natOf a "nth", ← str a "name")
  match ← kind j with
  | "truth" => return .lit (.bool (← flag j "v"))
  | "num" => return .lit (.num (← ratOf (← str j "v")))
  | "text" => return .lit (.text (← str j "v"))
  | "atom" => return .lit (.atom (← str j "of") (← str j "id"))
  | "var" => return .var (← str j "name")
  | "op" => return .op (← primOf (← str j "op")) (← each "args")
  | "written" => return .op (← primOf (← kind (← j.getObjVal? "sort"))) (← each "args")
  | "make" => return .make (← arm).1 (← arm).2 (← each "args")
  | "part" => return .part (← arm).1 (← arm).2 (← natOf j "nth") (← str j "name") (← sub "of")
  | "is" => return .is (← arm).1 (← arm).2 (← sub "of")
  | "choose" => return .choose (← (← arr j "cases").mapM (fun c => do
      return .mk (← termOf (← c.getObjVal? "when")) (← termOf (← c.getObjVal? "then"))))
  | "call" => return .call (← str j "of") (← (← arr j "sorts").mapM tyOf) (← each "args")
  | "loop" =>
    let vars := (← nameds j "vars").map (·.1)
    let over ← overOf (← j.getObjVal? "over")
    let down ← (← arr j "down").mapM Json.getBool?
    return .loop (← aggOf (← str j "what")) vars over (← each "when") (← each "then") down
  | "let" => return .let_ (← str j "name") (← sub "value") (← sub "then")
  | other => throw s!"no term is {other}"
partial def overOf (j : Json) : R Over := do
  let sub k := do termOf (← j.getObjVal? k)
  match ← kind j with
  | "members" => return .members (← sub "of")
  | "values" =>
    let (x, ty) ← named (← j.getObjVal? "value")
    return .values x ty (← sub "holds")
  | "range" => return .range (← sub "low") (← sub "high")
  | other => throw s!"no loop ranges over {other}"
end

def familyOf (j : Json) : R Family := do
  let arm j : R Arm := do return { name := ← str j "name", parts := ← nameds j "parts" }
  return { name := ← str j "name", of := ← natOf j "of", arms := ← (← arr j "arms").mapM arm }

def fnOf (j : Json) : R Fn := do
  let body ← match ← arr j "is" with
    | [] => pure none
    | [t] => pure (some (← termOf t))
    | _ => throw "a function of two bodies"
  return { name := ← str j "name", sorts := ← strs j "sorts", takes := ← nameds j "takes",
           gives := ← tyOf (← j.getObjVal? "gives"), body }

def factOf (j : Json) : R Fact := do
  let footing ← match ← str j "footing" with
    | "stated" => pure Footing.stated
    | "defines" => pure .defines
    | "owed" => pure .owed
    | other => throw s!"no fact is {other}"
  return { from_ := ← str j "from", footing, ofCall := ← flag j "of_call", sorts := ← strs j "sorts",
           holds := ← termOf (← j.getObjVal? "holds") }

def questionOf (j : Json) : R Question := do
  let asks ← match ← str j "asks" with
    | "always" => pure Asks.always
    | "sometimes" => pure .sometimes
    | "kept" => pure .kept
    | "takes" => pure .takes
    | "stated" => pure .stated
    | "condition" => pure .condition
    | other => throw s!"no question asks {other}"
  return { part := ← str j "part", asks, values := ← nameds j "values",
           functions := ← (← arr j "functions").mapM fnOf, given := ← (← arr j "given").mapM factOf,
           shares := ← strs j "shares", claim := ← termOf (← j.getObjVal? "claim") }

def goalOf (j : Json) : R Goal := do
  let asked ← j.getObjVal? "asked"
  let questions ← match ← kind asked with
    | "questions" => (← arr asked "each").mapM questionOf
    | _ => pure []
  return { about := ← str j "about", place := ← str j "at", form := ← str j "form",
           step := ← strs j "step", questions }

def sharedOf (j : Json) : R (String × Fact) := do
  return (← str j "name", ← factOf (← j.getObjVal? "fact"))

def designOf (j : Json) : R Design := do
  return { families := ← (← arr j "families").mapM familyOf,
           functions := ← (← arr j "functions").mapM fnOf,
           facts := ← (← arr j "facts").mapM sharedOf, goals := ← (← arr j "goals").mapM goalOf }

end FairCore

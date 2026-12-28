import FairCore.Value
/-!
The questions of a design as data: one constructor for each form
`fair questions` writes.
-/

namespace FairCore

/-- A sort of values. -/
inductive Ty where
  | truth | int | ratio | text
  | list (of : Ty)
  | set (of : Ty)
  | map (key held : Ty)
  | data (family : String) (args : List Ty)
  | opaque (name : String)
  deriving Repr, Inhabited, BEq

/-- The closed operations. -/
inductive Prim where
  | not | and | or | implies | iff
  | eq | lt | le
  | add | sub | mul | div | neg | abs | wholePart
  | union | inter | without | subset | member | concat
  | list | set | map | range
  | length | first | index | take | drop | nth | insertAt | replaceAt | flatten | zip | median
  | lookup | keys | values | entries | setOf | dedupe | orderedUnion | unionAll
  | splitOnce | split | startsWith | endsWith | contains | lines | splitLines | trim | trimEnd
  | paragraphs | head | tail | lower | words | chars | decimal | parseDecimal
  | under | pathText | absolute | plain | parent | extension | baseName | stem | joinPath
  deriving Repr, DecidableEq, Inhabited

/-- What a loop makes of its members. -/
inductive Agg where
  | every | some | count | sum | list | set | least | greatest | first | last
  deriving Repr, DecidableEq, Inhabited

mutual
inductive Term where
  | lit (v : Value)
  | var (name : String)
  | op (p : Prim) (args : List Term)
  | make (nth : Nat) (arm : String) (args : List Term)
  /-- A part of a value of an arm, by its place and name. -/
  | part (nth : Nat) (arm : String) (at_ : Nat) (name : String) (of : Term)
  | is (nth : Nat) (arm : String) (of : Term)
  | choose (cases : List Case)
  | call (f : String) (sorts : List Ty) (args : List Term)
  | loop (what : Agg) (vars : List String) (over : Over) (when_ : List Term) (then_ : List Term)
      (down : List Bool)
  | let_ (name : String) (value then_ : Term)
inductive Case where
  | mk (when_ then_ : Term)
inductive Over where
  | members (of : Term)
  /-- The values of a sort for which a condition on the name holds. -/
  | values (name : String) (ty : Ty) (holds : Term)
  | range (low high : Term)
end

instance : Inhabited Term := ⟨.lit .bad⟩
instance : Inhabited Case := ⟨.mk default default⟩
instance : Inhabited Over := ⟨.members default⟩

/-- A name with the sort of what it stands for. -/
abbrev Named := String × Ty

structure Arm where
  name : String
  parts : List Named
  deriving Repr, Inhabited

/-- A family of data: its arms, over the sorts `parameter 0` and on. -/
structure Family where
  name : String
  of : Nat
  arms : List Arm
  deriving Repr, Inhabited

/-- A function, with its body where it has one. -/
structure Fn where
  name : String
  sorts : List String
  takes : List Named
  gives : Ty
  body : Option Term
  deriving Inhabited

/-- How a proof may take a fact. -/
inductive Footing where
  /-- As it is: the design states it. -/
  | stated
  /-- As what a function or a value is. -/
  | defines
  /-- Not at all: it follows, or it is a law of std to be shown once. -/
  | owed
  deriving Repr, DecidableEq, Inhabited

structure Fact where
  from_ : String
  footing : Footing
  ofCall : Bool
  sorts : List String
  holds : Term
  deriving Inhabited

/-- What a question asks. -/
inductive Asks where
  | always | sometimes | kept | takes | stated | condition
  deriving Repr, DecidableEq, Inhabited

structure Question where
  part : String
  asks : Asks
  values : List Named
  functions : List Fn
  given : List Fact
  /-- The names of the shared facts it is given. -/
  shares : List String
  claim : Term
  deriving Inhabited

structure Goal where
  about : String
  place : String
  form : String
  step : List String
  questions : List Question
  deriving Inhabited

/-- What the questions of a design share, and the questions. -/
structure Design where
  families : List Family
  functions : List Fn
  facts : List (String × Fact)
  goals : List Goal
  deriving Inhabited

end FairCore

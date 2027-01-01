import FairCore.Syntax
/-!
What each closed operation gives. An operand with no value, or one that is not
what the operation reads, gives no value, except where the operators of logic
are settled by the other operand.
-/

namespace FairCore

@[reducible] def tt : Value := .bool true
@[reducible] def ff : Value := .bool false

def notV : Value → Value
  | .bool b => .bool (!b)
  | _ => .bad

def andV (a b : Value) : Value :=
  if a = ff ∨ b = ff then ff else if a = tt ∧ b = tt then tt else .bad

def orV (a b : Value) : Value := notV (andV (notV a) (notV b))
def impliesV (a b : Value) : Value := orV (notV a) b

def iffV : Value → Value → Value
  | .bool a, .bool b => .bool (a == b)
  | _, _ => .bad

/-- `v`, where each of `args` has a value. -/
def strict (args : List Value) (v : Value) : Value := if .bad ∈ args then .bad else v

def eqV (a b : Value) : Value := strict [a, b] (.bool (a = b))

/-- The order of numbers, texts, truths and arms with no parts. No other values
are in an order a rule may rest on. -/
def orderV (n : Rat → Rat → Bool) (s : String → String → Bool) (i : Nat → Nat → Bool) :
    Value → Value → Value
  | .num a, .num b => .bool (n a b)
  | .text a, .text b => .bool (s a b)
  | .bool a, .bool b => .bool (i a.toNat b.toNat)
  | .make a _ [], .make b _ [] => .bool (i a b)
  | _, _ => .bad

def ltV : Value → Value → Value := orderV (· < ·) (· < ·) (· < ·)
def leV : Value → Value → Value := orderV (· ≤ ·) (fun a b => !(b < a)) (· ≤ ·)

def arithV (f : Rat → Rat → Rat) : Value → Value → Value
  | .num a, .num b => .num (f a b)
  | _, _ => .bad

def members? : Value → Option (List Value)
  | .list xs => some xs
  | .set xs => some xs
  | _ => none

def setsV (f : List Value → List Value → Value) (a b : Value) : Value :=
  match members? a, members? b with
  | some xs, some ys => f xs ys
  | _, _ => .bad

def int (n : Int) : Value := .num n
def natV (n : Nat) : Value := .num (n : Rat)

/-- The int a value is. -/
def int? : Value → Option Int
  | .num q => if q.den = 1 then some q.num else none
  | _ => none

/-- The whole numbers from `lo` to `hi`. -/
def ints (lo hi : Int) : List Value :=
  (List.range (hi - lo + 1).toNat).map (fun (i : Nat) => int (lo + i))

def pairs : List Value → List (Value × Value)
  | k :: v :: rest => (k, v) :: pairs rest
  | _ => []

/-! ### Texts, read as lists of characters -/

def isSpace (c : Char) : Bool :=
  let n := c.toNat
  (9 ≤ n && n ≤ 13) || n == 32 || n == 0x85 || n == 0xA0 || n == 0x1680
    || (0x2000 ≤ n && n ≤ 0x200A) || n == 0x2028 || n == 0x2029 || n == 0x202F
    || n == 0x205F || n == 0x3000

def ofChars (cs : List Char) : Value := .text (String.ofList cs)

def trimStartC (cs : List Char) : List Char := cs.dropWhile isSpace
def trimEndC (cs : List Char) : List Char := (cs.reverse.dropWhile isSpace).reverse

/-- The parts of `cs` between each `sep`. -/
def splitC (sep : Char) : List Char → List (List Char)
  | [] => [[]]
  | c :: cs => if c = sep then [] :: splitC sep cs else
    match splitC sep cs with
    | p :: ps => (c :: p) :: ps
    | [] => [[c]]

/-- The lines of `cs`: a last line that is empty is none, and a line's own end
may be a return and a newline. -/
def linesC (cs : List Char) : List (List Char) :=
  let parts := splitC '\n' cs
  let whole := parts.dropLast.map (fun l => if l.getLast? = some '\r' then l.dropLast else l)
  match parts.getLast? with
  | some [] => whole
  | some last => whole ++ [last]
  | none => whole

/-- `cs` cut at the first `sep`. -/
def cutC (sep : List Char) : List Char → Option (List Char × List Char)
  | [] => if sep = [] then some ([], []) else none
  | c :: cs => if sep.isPrefixOf (c :: cs) then some ([], (c :: cs).drop sep.length) else
    (cutC sep cs).map (fun r => (c :: r.1, r.2))

/-- The parts of `cs` between each place of `sep`, cut at most as often as the number says. -/
def partsC (sep : List Char) : Nat → List Char → List (List Char)
  | 0, cs => [cs]
  | n + 1, cs => match cutC sep cs with
    | some (part, rest) => part :: partsC sep n rest
    | none => [cs]

def wordsC (cs : List Char) : List (List Char) :=
  let step := fun (c : Char) (acc : List (List Char)) =>
    if isSpace c then [] :: acc else match acc with
      | w :: ws => (c :: w) :: ws
      | [] => [[c]]
  (cs.foldr step [[]]).filter (· ≠ [])

/-- Each run of lines that blank lines part. -/
def blocks (lines : List (List Char)) : List (List (List Char)) :=
  let step := fun (l : List Char) (acc : List (List (List Char))) =>
    if trimStartC l = [] then [] :: acc else match acc with
      | b :: bs => (l :: b) :: bs
      | [] => [[l]]
  (lines.foldr step [[]]).filter (· ≠ [])

def joinC (sep : List Char) : List (List Char) → List Char
  | [] => []
  | [l] => l
  | l :: ls => l ++ sep ++ joinC sep ls

def dropSlashes (cs : List Char) : List Char := (cs.reverse.dropWhile (· = '/')).reverse

/-- `cs` cut at its last `sep`. -/
def rcutC (sep : Char) (cs : List Char) : Option (List Char × List Char) :=
  let back := cs.reverse
  let last := back.takeWhile (· ≠ sep)
  match back.dropWhile (· ≠ sep) with
  | _ :: before => some (before.reverse, last.reverse)
  | [] => none

def lastStep (cs : List Char) : List Char :=
  let last := match rcutC '/' (dropSlashes cs) with
    | some (_, last) => last
    | none => dropSlashes cs
  if last = ['.', '.'] then [] else last

def splitName (cs : List Char) : List Char × List Char :=
  match rcutC '.' (lastStep cs) with
  | some (stem, ext) => if stem = [] then (lastStep cs, []) else (stem, ext)
  | none => (lastStep cs, [])

def parentC (cs : List Char) : List Char :=
  match rcutC '/' (dropSlashes cs) with
  | some ([], _) => ['/']
  | some (parent, _) => parent
  | none => []

def joinPathC (p q : List Char) : List Char :=
  if q.head? = some '/' ∨ p = [] then q else dropSlashes p ++ '/' :: q

def underC (p q : List Char) : Bool :=
  if q = [] then p = []
  else if dropSlashes q = [] then p.head? = some '/'
  else (dropSlashes q).isPrefixOf (dropSlashes p) &&
    match (dropSlashes p).drop (dropSlashes q).length with
    | [] => true
    | c :: _ => c = '/'

def digits? (cs : List Char) : Option Nat :=
  if cs = [] ∨ !cs.all Char.isDigit then none
  else some (cs.foldl (fun n c => n * 10 + (c.toNat - 48)) 0)

def signed (cs : List Char) : Bool × List Char :=
  match cs with
  | '-' :: rest => (true, rest)
  | '+' :: rest => (false, rest)
  | _ => (false, cs)

/-- The number a text writes in base ten. -/
def parseDecimalC (cs : List Char) : Option Rat := do
  let (negative, rest) := signed cs
  let (mantissa, exponent) := (rest.takeWhile (fun c => c ≠ 'e' && c ≠ 'E'),
    rest.dropWhile (fun c => c ≠ 'e' && c ≠ 'E'))
  let (whole, fraction) := (mantissa.takeWhile (· ≠ '.'), (mantissa.dropWhile (· ≠ '.')).drop 1)
  if whole = [] ∧ fraction = [] then none
  let w ← digits? (if whole = [] then ['0'] else whole)
  let f ← if fraction = [] then some 0 else digits? fraction
  let e : Int ← match exponent with
    | [] => some 0
    | _ :: run => (digits? (signed run).2).map (fun (n : Nat) => if (signed run).1 then -(n : Int) else n)
  let n : Rat := ((w : Rat) + (f : Rat) / (10 : Rat) ^ fraction.length) * (10 : Rat) ^ e
  some (if negative then -n else n)

def texts (ls : List (List Char)) : Value := .list (ls.map ofChars)

/-- A place in a list as a count: below zero is zero. -/
def count? (v : Value) : Option Nat := (int? v).map Int.toNat

def textOp (f : List Char → Value) : Value → Value
  | .text s => f s.toList
  | _ => .bad

def textOp2 (f : List Char → List Char → Value) : Value → Value → Value
  | .text s, .text t => f s.toList t.toList
  | _, _ => .bad

/-- The members of `xs` not in `seen`, each once, in the place it first has. -/
def onceEach (seen : List Value) : List Value → List Value
  | [] => []
  | x :: xs => if x ∈ seen then onceEach seen xs else x :: onceEach (x :: seen) xs

/-- The insertion of `v` in order, after those equal to it. -/
def insertDup (v : Value) : List Value → List Value
  | [] => [v]
  | x :: xs => if v.cmp x = .lt then v :: x :: xs else x :: insertDup v xs

/-- The lower case of a text past ASCII: some text, of which nothing is known. -/
opaque lowerBeyond (s : List Char) : List Char

/-- Every list of `xss` after the one before it, where each is some. -/
def joined (xss : List (Option (List Value))) : Option (List Value) :=
  xss.foldr (fun p acc => p.bind (fun p => acc.map (p ++ ·))) (some [])

/-- How long a text, a list or a set is. -/
def lengthV : Value → Value
  | .text s => natV s.toList.length
  | v => match members? v with
    | some xs => natV xs.length
    | none => .bad

/-- What the operation `p` gives of `args`. -/
def prim (p : Prim) (args : List Value) : Value :=
  match p, args with
  | .not, [a] => notV a
  | .and, [a, b] => andV a b
  | .or, [a, b] => orV a b
  | .implies, [a, b] => impliesV a b
  | .iff, [a, b] => iffV a b
  | .eq, [a, b] => eqV a b
  | .lt, [a, b] => ltV a b
  | .le, [a, b] => leV a b
  | .add, [a, b] => arithV (· + ·) a b
  | .sub, [a, b] => arithV (· - ·) a b
  | .mul, [a, b] => arithV (· * ·) a b
  | .div, [a, b] => if b = .num 0 then .bad else arithV (· / ·) a b
  | .neg, [.num a] => .num (-a)
  | .wholePart, [.num a] => int a.floor
  | .abs, [.num a] => .num (if a < 0 then -a else a)
  | .union, [a, b] => setsV (fun xs ys => .set (canon (xs ++ ys))) a b
  | .inter, [a, b] => setsV (fun xs ys => .set (canon (xs.filter (· ∈ ys)))) a b
  | .without, [a, b] => setsV (fun xs ys => .set (canon (xs.filter (· ∉ ys)))) a b
  | .subset, [a, b] => setsV (fun xs ys => .bool (xs.all (· ∈ ys))) a b
  | .member, [a, b] => match members? b with
    | some xs => strict [a] (.bool (a ∈ xs))
    | none => .bad
  | .concat, [.text s, .text t] => .text (s ++ t)
  | .concat, [.list xs, .list ys] => .list (xs ++ ys)
  | .list, xs => strict xs (.list xs)
  | .set, xs => strict xs (.set (canon xs))
  | .map, xs => strict xs (mapOf (pairs xs))
  | .range, [.num lo, .num hi] => .set (canon (ints lo.ceil hi.floor))
  -- The length is asked of a text or a collection, an arm of their sum.
  | .length, [.make _ _ [v]] => lengthV v
  | .length, [v] => lengthV v
  | .first, [.list xs] => optV xs.head?
  | .index, [.list xs, x] => strict [x] (optV ((xs.findIdx? (· = x)).map natV))
  | .take, [.list xs, n] => match count? n with
    | some n => .list (xs.take n)
    | none => .bad
  | .drop, [.list xs, n] => match count? n with
    | some n => .list (xs.drop n)
    | none => .bad
  | .nth, [.list xs, n] => match int? n with
    | some n => if n < 0 then noneV else optV xs[n.toNat]?
    | none => .bad
  | .insertAt, [.list xs, n, v] => match count? n with
    | some n => strict [v] (.list (xs.take n ++ v :: xs.drop n))
    | none => .bad
  | .replaceAt, [.list xs, n, v] => match int? n with
    | some n => strict [v] (.list (if n < 0 then xs else xs.set n.toNat v))
    | none => .bad
  | .flatten, [.list xs] =>
    (joined (xs.map (fun | .list ys => some ys | _ => none))).elim .bad .list
  | .zip, [.list xs, .list ys] => .list ((xs.zip ys).map (fun p => pairV p.1 p.2))
  | .median, [.list xs] => optV (xs.foldr insertDup [])[xs.length / 2]?
  | .lookup, [.map ks vs, k] => strict [k] (optV (lookupV k ks vs))
  | .keys, [.map ks _] => .set ks
  | .values, [.map _ vs] => .list vs
  | .entries, [.map ks vs] => .set (canon ((ks.zip vs).map (fun p => pairV p.1 p.2)))
  | .setOf, [.list xs] => .set (canon xs)
  | .dedupe, [.list xs] => .list (onceEach [] xs)
  | .orderedUnion, [.list xs, .list ys] => .list (xs ++ onceEach xs ys)
  | .unionAll, [a] => match members? a with
    | some xs => (joined (xs.map members?)).elim .bad (fun ys => .set (canon ys))
    | none => .bad
  | .splitOnce, [a, b] => textOp2 (fun s sep =>
      optV ((cutC sep s).map (fun p => pairV (ofChars p.1) (ofChars p.2)))) a b
  | .split, [a, b] => textOp2 (fun s sep =>
      texts (if sep.isEmpty then [s] else partsC sep s.length s)) a b
  | .startsWith, [a, b] => textOp2 (fun s t => .bool (t.isPrefixOf s)) a b
  | .endsWith, [a, b] => textOp2 (fun s t => .bool (t.reverse.isPrefixOf s.reverse)) a b
  | .contains, [a, b] => textOp2 (fun s t => .bool (cutC t s).isSome) a b
  | .lines, [a] => textOp (fun s => natV (linesC s).length) a
  | .splitLines, [a] => textOp (fun s => texts (linesC s)) a
  | .trim, [a] => textOp (fun s => ofChars (trimEndC (trimStartC s))) a
  | .trimEnd, [a] => textOp (fun s => ofChars (trimEndC s)) a
  | .paragraphs, [a] => textOp (fun s => texts ((blocks (linesC s)).map (joinC ['\n']))) a
  | .head, [.text s, n] => match count? n with
    | some n => ofChars (s.toList.take n)
    | none => .bad
  | .tail, [.text s, n] => match count? n with
    | some n => ofChars (s.toList.drop (s.toList.length - n))
    | none => .bad
  | .lower, [a] => textOp (fun s =>
      ofChars (if s.all (·.toNat < 128) then s.map Char.toLower else lowerBeyond s)) a
  | .words, [a] => textOp (fun s => texts (wordsC s)) a
  | .chars, [a] => textOp (fun s => .list (s.map (fun c => ofChars [c]))) a
  | .decimal, [a] => match int? a with
    | some n => .text (toString n)
    | none => .bad
  | .parseDecimal, [a] => textOp (fun s => optV ((parseDecimalC s).map .num)) a
  | _, _ => .bad

/-! ### What the checker computes of a graph -/

/-- What the edges `es`, each from the first to the second, lead to from `s`: an edge
from what is held is followed once. -/
def reachL : Nat → List (Value × Value) → List Value → List Value
  | 0, _, s => s
  | n + 1, es, s => match es.find? (fun e => e.1 ∈ s) with
    | none => s
    | some e => reachL n (es.erase e) (e.2 :: s)

/-- The ends of an edge. -/
def edge? : Value → Option (Value × Value)
  | .make _ _ [a, b] => some (a, b)
  | _ => none

/-- What the edges `es` lead to from the members of `s`, those with them. -/
def reachV : Value → Value → Value
  | .set es, .set s => .set (canon (reachL es.length (es.filterMap edge?) s))
  | _, _ => .bad

/-- A `std.paths.path` record holding `s`. -/
def pathV (s : String) : Value := .make 0 "std.paths.path" [.text s]

def pathOp (f : List Char → Value) : Value → Value
  | .make 0 "std.paths.path" [.text s] => f s.toList
  | _ => .bad

def pathOp2 (f : List Char → List Char → Value) : Value → Value → Value
  | .make 0 "std.paths.path" [.text p], .make 0 "std.paths.path" [.text q] => f p.toList q.toList
  | _, _ => .bad

/-- What the checker computes of a function no body gives and no operation stands for. -/
def computed : String → List Value → Value
  | "std.graph.reach", [es, s] => reachV es s
  | "std.paths.under", [a, b] => pathOp2 (fun p q => .bool (underC p q)) a b
  | "std.paths.plain", [a] => pathOp (fun s =>
      .bool ((splitC '/' s).all (fun p => p ≠ [] && p.head? ≠ some '.'))) a
  | "std.paths.parent", [a] => pathOp (fun s => pathV (String.ofList (parentC s))) a
  | "std.paths.extension", [a] => pathOp (fun s => ofChars (splitName s).2) a
  | "std.paths.base_name", [a] => pathOp (fun s => pathV (String.ofList (lastStep s))) a
  | "std.paths.stem", [a] => pathOp (fun s => pathV (String.ofList (splitName s).1)) a
  | "std.paths.join_path", [a, b] => pathOp2 (fun p q => pathV (String.ofList (joinPathC p q))) a b
  | _, _ => .bad

end FairCore

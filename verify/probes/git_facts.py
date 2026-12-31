#!/usr/bin/env python3
"""Asks the installed git about one fact that std.git states.

Usage: git_facts.py FACT, such as takes_ref.a_name_it_refuses

It prints `holds`, or the first answer of git that departs from the fact. Each
fact is asked in a small repository of its own in a temporary folder, which no
setting of the user or the machine reaches.
"""
import functools
import itertools
import json
import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path

STD_GIT = Path(__file__).parents[2] / "crates/language/fair-std/std/git.fair"


def stated(name):
    """The value of the const `name` of std.git."""
    text = STD_GIT.read_text("utf-8")
    said = re.search(rf'^const {name}: [^=]* = (\[.*?^\]|"[^\n]*")$', text, re.M | re.S)
    return json.loads(said[1])


PLAIN = stated("plain_branch_letters")
NEVER_HELD = stated("no_branch_holds")
STEPS = ["", "a", "B-1", "refs", "HEAD", "-", ".", "/", ".lock", "@{", "@", "a/b", "refs/x", " ", "~", "\\"]
HOLDING = [f"{folder}a{sign}b" for folder in ("", "refs/") for sign in ["", *NEVER_HELD]]
NAMES = sorted({a + b for a in STEPS for b in STEPS} | set(HOLDING))
# Those that a fact asks each pair of.
PAIRED = sorted({*STEPS, "HEAD-", "a.b", "a/HEAD", "refs/a/b", "refs/x.lock", "refs/x/.a", "x@"})


class Departs(Exception):
    """An answer of git that is not what the fact says."""


def hold(fact, *said):
    if not fact:
        raise Departs(" ".join(repr(one) for one in said))


class Repo:
    """A repository with two merges of the same two commits, and one commit apart."""

    def __init__(self, root):
        self.root = Path(root)
        alone = {"HOME": root, "XDG_CONFIG_HOME": root, "GIT_CONFIG_NOSYSTEM": "1", "LC_ALL": "C"}
        named = {f"GIT_{who}_{what}": said for who in ("AUTHOR", "COMMITTER") for what, said in
                 (("NAME", "probe"), ("EMAIL", "probe@example.invalid"), ("DATE", "1700000000 +0000"))}
        kept = {name: said for name, said in os.environ.items() if not name.startswith("GIT_")}
        self.env = {**kept, **alone, **named}
        self.main = self.root / "main"
        self.main.mkdir()
        self.git("init", "-q")
        self.empty = self.git("mktree", input="")
        blob = self.git("hash-object", "-w", "--stdin", input="a line\n")
        self.files = self.git("mktree", input=f"100644 blob {blob}\tnotes\n")
        self.start = self.commit([], "start")
        self.left = self.commit([self.start], "left")
        self.right = self.commit([self.start], "right", self.files)
        self.met = self.commit([self.left, self.right], "met")
        self.crossed = self.commit([self.right, self.left], "met")
        self.past_both = self.commit([self.met], "past both")
        self.apart = self.commit([], "apart")
        self.commits = [self.start, self.left, self.right, self.met, self.crossed,
                        self.past_both, self.apart]
        self.pairs = list(itertools.product(self.commits, repeat=2))

    def run(self, *args, input=None, at=None):
        return subprocess.run(["git", *args], cwd=at or self.main, env=self.env, input=input,
                              capture_output=True, text=True, check=False)

    def git(self, *args, input=None, at=None):
        done = self.run(*args, input=input, at=at)
        if done.returncode != 0:
            raise RuntimeError(f"git {' '.join(args)}: {done.stderr.strip()}")
        return done.stdout.strip()

    def commit(self, parents, message, tree=None):
        given = [word for parent in parents for word in ("-p", parent)]
        return self.git("commit-tree", tree or self.empty, *given, input=message)

    def says(self, *args, no=1):
        """Whether git says yes, where it ends with the code `no` to say no."""
        done = self.run(*args)
        if done.returncode not in (0, no):
            raise RuntimeError(f"git {' '.join(args)}: {done.returncode} {done.stderr.strip()}")
        return done.returncode == 0

    @functools.cache
    def ancestor(self, a, b):
        return self.says("merge-base", "--is-ancestor", a, b)

    def merge_base(self, a, b):
        return self.git("merge-base", a, b) if self.says("merge-base", a, b) else None

    def past(self, since, to):
        left_out = [f"^{since}"] if since else []
        return self.git("rev-list", "--topo-order", "--reverse", to, *left_out).split()

    def takes_branch(self, name):
        return self.says("check-ref-format", "--branch", name, no=128)

    def takes_ref(self, name):
        # Git reads a name that starts with a dash as an option.
        return not name.startswith("-") and self.says("check-ref-format", name)

    def takes_ref_step(self, step):
        return "/" not in step and self.takes_ref(f"refs/{step}")

    def at(self, ref):
        return self.run("rev-parse", "--verify", "-q", ref).stdout.strip() or None


def plain_steps(name):
    return all(step and set(step) <= set(PLAIN) for step in name.split("/"))


def refused_branch(name):
    return (name in ("", "HEAD") or name.startswith(("-", ".", "/"))
            or name.endswith((".lock", ".", "/")) or any(sign in name for sign in NEVER_HELD))


def refused_ref(name):
    return name.endswith((".lock", ".", "/")) or any(sign in name for sign in NEVER_HELD)


def object_ids_differ(repo):
    contents = ["", "a", "a\n", "tree", "blob 1"]
    ids = [repo.git("hash-object", "--stdin", input=one) for one in contents]
    ids += [repo.git("hash-object", "-t", "tree", "--stdin", input=""), repo.files, *repo.commits]
    hold(len(set(ids)) == len(ids), ids)


def object_id_is_hex(repo):
    for one in [repo.empty, repo.files, *repo.commits]:
        hold(one and set(one) <= set("0123456789abcdef"), one)


def branches_refused(repo):
    for name in NAMES:
        hold(not (refused_branch(name) and repo.takes_branch(name)), name)


def branches_taken(repo):
    for name in NAMES:
        if plain_steps(name) and not name.startswith("-") and name != "HEAD":
            hold(repo.takes_branch(name), name)


def branches_joined(repo):
    taken = [name for name in PAIRED if repo.takes_branch(name)]
    for one, other in itertools.product(taken, repeat=2):
        hold(repo.takes_branch(f"{one}-{other}"), one, other)


def refs_of_branches(repo):
    """The ref that git has each branch at."""
    refs = {}
    for name in filter(repo.takes_branch, NAMES):
        repo.git("switch", "-q", "-C", name, repo.start)
        refs[name] = repo.git("symbolic-ref", "HEAD")
        repo.git("switch", "-q", "--detach")
        repo.git("branch", "-q", "-D", name)
    return refs


def branches_beside_head(repo):
    for name, ref in refs_of_branches(repo).items():
        hold(ref != "HEAD", name)


def branches_at_own_refs(repo):
    names = {}
    for name, ref in refs_of_branches(repo).items():
        hold(ref not in names, name, names.get(ref), ref)
        names[ref] = name


def refs_refused(repo):
    for name in NAMES:
        hold(not (refused_ref(name) and repo.takes_ref(name)), name)


def refs_taken(repo):
    for name in NAMES:
        if name.startswith("refs/") and plain_steps(name):
            hold(repo.takes_ref(name), name)


def ref_steps_taken(repo):
    for step in NAMES:
        if step and set(step) <= set(PLAIN):
            hold(repo.takes_ref_step(step), step)


def refs_in_folders(repo, inner):
    folders = [name for name in PAIRED if repo.takes_ref(name)]
    for folder, step in itertools.product(folders, filter(inner, PAIRED)):
        hold(repo.takes_ref(f"{folder}/{step}"), folder, step)


def parents_come_before(repo):
    for one in repo.commits:
        for line in repo.git("cat-file", "commit", one).split("\n\n")[0].splitlines():
            kind, said = line.split(" ", 1)
            hold(kind != "parent" or repo.ancestor(said, one), said, one)


def own_ancestor(repo):
    for one in repo.commits:
        hold(repo.ancestor(one, one), one)


def base_from_both(repo):
    for a, b in repo.pairs:
        base = repo.merge_base(a, b)
        hold(base is None or (repo.ancestor(base, a) and repo.ancestor(base, b)), a, b, base)


def base_is_nearest(repo):
    for a, b in repo.pairs:
        base = repo.merge_base(a, b)
        for one in repo.commits if base else []:
            nearer = repo.ancestor(one, a) and repo.ancestor(one, b) and repo.ancestor(base, one)
            hold(not nearer or one == base, a, b, base, one)


def base_none_only_apart(repo):
    for a, b in repo.pairs:
        if repo.merge_base(a, b) is None:
            shared = [c for c in repo.commits if repo.ancestor(c, a) and repo.ancestor(c, b)]
            hold(not shared, a, b, shared)


def base_is_the_older(repo):
    for a, b in repo.pairs:
        base = repo.merge_base(a, b)
        hold(not repo.ancestor(a, b) or base == a, a, b, base)
        hold(not repo.ancestor(b, a) or base == b, a, b, base)


def commits_differ(repo):
    made = {}
    commits = [repo.start, repo.left, repo.right, repo.apart]
    lists = [list(one) for size in range(4) for one in itertools.permutations(commits, size)]
    for parents, message in itertools.product(lists, ["", "one", "one\n"]):
        done = repo.commit(parents, message)
        hold(done not in made, parents, message, made.get(done))
        made[done] = (parents, message)


def commit_from_parents(repo):
    for parents in ([repo.start], [repo.left, repo.right], [repo.apart, repo.start, repo.left]):
        done = repo.commit(parents, "one")
        for parent in parents:
            hold(repo.ancestor(parent, done), parent, done)


def some_head(repo):
    for size in range(1, len(repo.commits) + 1):
        for among in itertools.combinations(repo.commits, size):
            heads = set(repo.git("merge-base", "--independent", *among).split())
            own = {c for c in among if not any(d != c and repo.ancestor(c, d) for d in among)}
            hold(heads and heads == own, among, heads)


def past_is_what_only_to_has(repo):
    for since, to in itertools.product([None, *repo.commits], repo.commits):
        past = repo.past(since, to)
        for one in repo.commits:
            own = repo.ancestor(one, to) and not (since and repo.ancestor(one, since))
            hold((one in past) == own, since, to, one)


def past_once(repo):
    for since, to in itertools.product([None, *repo.commits], repo.commits):
        past = repo.past(since, to)
        hold(len(set(past)) == len(past), since, to)


def past_oldest_first(repo):
    for since, to in itertools.product([None, *repo.commits], repo.commits):
        for old, new in itertools.combinations(repo.past(since, to), 2):
            hold(not repo.ancestor(new, old), since, to, old, new)


def first_parents_past(repo):
    for since, to in repo.pairs:
        for one in repo.git("rev-list", "--first-parent", to, f"^{since}").split():
            hold(repo.ancestor(one, to) and not repo.ancestor(one, since), since, to, one)


def patch_of_nothing(repo):
    hold(repo.git("diff-tree", "-p", repo.empty, repo.empty) == "", "the same tree")
    hold(repo.git("diff-tree", "-p", repo.empty, repo.files) != "", "another tree")


def patches_differ(repo):
    patches = {}
    for name, held in itertools.product(["a", "b"], ["", "one\n", "one\n\n", "--- a/b\n"]):
        blob = repo.git("hash-object", "-w", "--stdin", input=held)
        tree = repo.git("mktree", input=f"100644 blob {blob}\t{name}\n")
        patch = repo.run("diff-tree", "-p", "--full-index", repo.empty, tree).stdout
        hold(patch not in patches, name, held, patches.get(patch))
        patches[patch] = (name, held)


def keeps_edit(repo, *moves):
    """Whether an edit of a file that both commits hold alike stays over a move."""
    own = repo.git("hash-object", "-w", "--stdin", input="kept\n")
    more = repo.git("mktree", input=f"100644 blob {own}\tedited\n")
    both = repo.git("mktree", input=f"100644 blob {own}\tedited\n100644 blob {own}\tother\n")
    was, to = repo.commit([], "was", more), repo.commit([], "to", both)
    repo.git("update-ref", "refs/heads/to", to)
    repo.git("checkout", "-q", "-B", "was", was)
    (repo.main / "edited").write_text("edited\n")
    repo.git(*moves)
    hold((repo.main / "other").exists(), "the move brought the other file")
    hold((repo.main / "edited").read_text() == "edited\n", "the edit stays")


def one_ref_moves(repo):
    ref = "refs/heads/probe"
    absent = "0" * len(repo.start)
    for held, said, to in itertools.product([None, repo.left], [None, repo.left, repo.right],
                                            [repo.met]):
        repo.run("update-ref", "-d", ref)
        if held:
            repo.git("update-ref", ref, held)
        repo.run("update-ref", ref, to, said or absent)
        hold(repo.at(ref) in (to, held), held, said, repo.at(ref))
        hold(held == said or repo.at(ref) == held, held, said, repo.at(ref))


def two_refs_move(repo):
    a, b = "refs/heads/a", "refs/heads/b"
    for a_said, b_said in itertools.product([repo.left, repo.right], repeat=2):
        for ref in (a, b):
            repo.git("update-ref", ref, repo.left)
        moves = f"update {a} {repo.met} {a_said}\nupdate {b} {repo.crossed} {b_said}\n"
        repo.run("update-ref", "--stdin", input=moves)
        now = (repo.at(a), repo.at(b))
        stays = (repo.left, repo.left)
        hold(now in (stays, (repo.met, repo.crossed)), a_said, b_said, now)
        hold((a_said, b_said) == stays or now == stays, a_said, b_said, now)


def trailers_are_trimmed(repo):
    for message in ["Fix it\n\nCloses: 4\nAsked-by:   one  \n", "No trailer\n",
                    "One\n\nKey:\nOther: a\n  folded line\n", "One\n\n: no key\nCloses: 4\n"]:
        for line in repo.git("interpret-trailers", "--parse", input=message).splitlines():
            key, sign, value = line.partition(":")
            hold(key and sign, message, line)
            hold(value.removeprefix(" ").strip() == value.removeprefix(" "), message, line)


def linked(repo):
    repo.git("update-ref", "refs/heads/side", repo.left)
    where = repo.root / "linked"
    repo.git("worktree", "add", "-q", str(where), "side")
    return where


def gitdir_only_of_a_file(repo):
    where = linked(repo)
    hold((where / ".git").read_text().startswith("gitdir: "), "a linked worktree has a file")
    hold((repo.main / ".git").is_dir(), "the main worktree has a folder")


def root_is_nearest(repo):
    inner = repo.main / "folder" / "inner"
    inner.mkdir(parents=True)
    repo.git("init", "-q", at=inner)
    for root in (repo.main, linked(repo), inner):
        (root / "deep" / "er").mkdir(parents=True)
        for at in (root, root / "deep", root / "deep" / "er"):
            nearest = next(one for one in (at, *at.parents) if (one / ".git").exists())
            top = Path(repo.git("rev-parse", "--show-toplevel", at=at))
            hold(top == nearest.resolve(), at, top)


def common_dir(repo, at):
    return (at / repo.git("rev-parse", "--git-common-dir", at=at)).resolve()


def common_dir_of_linked(repo):
    where = linked(repo)
    common, own = common_dir(repo, where), Path(repo.git("rev-parse", "--absolute-git-dir", at=where))
    hold(common == (repo.main / ".git").resolve() and common != own, common, own)
    of_main = Path(repo.git("rev-parse", "--absolute-git-dir"))
    hold(common_dir(repo, repo.main) == of_main, of_main)


def root_of_common(repo):
    top = Path(repo.git("rev-parse", "--show-toplevel"))
    hold(top == (repo.main / ".git").resolve().parent, top)
    bare = repo.root / "bare"
    repo.git("init", "-q", "--bare", str(bare))
    hold(common_dir(repo, bare) == bare.resolve(), bare)


FACTS = {
    "object_id_of.each_content_has_its_own": object_ids_differ,
    "object_id_text.is_written_in_hex": object_id_is_hex,
    "takes_branch.a_name_it_refuses": branches_refused,
    "takes_branch.a_plain_name_is_taken": branches_taken,
    "branch_ref": branches_beside_head,
    "one_ref_per_branch": branches_at_own_refs,
    "dashed.it_is_taken_where_both_are": branches_joined,
    "takes_ref.a_name_it_refuses": refs_refused,
    "takes_ref.a_plain_name_is_taken": refs_taken,
    "takes_ref_step.a_plain_step_is_taken": ref_steps_taken,
    "ref_in.it_is_taken_where_both_are": lambda repo: refs_in_folders(repo, repo.takes_ref_step),
    "ref_in.each_branch_is_taken_in_a_folder": lambda repo: refs_in_folders(repo, repo.takes_branch),
    "commit_at": parents_come_before,
    "ancestor.a_commit_is_its_own": own_ancestor,
    "merge_base.both_come_from_it": base_from_both,
    "merge_base.no_shared_one_is_nearer": base_is_nearest,
    "merge_base.there_is_none_only_where_none_is_shared": base_none_only_apart,
    "merge_base.it_is_the_one_the_other_comes_from": base_is_the_older,
    "commit_on.each_has_its_own": commits_differ,
    "commit_on.comes_from_each_parent": commit_from_parents,
    "heads_of.has_one": some_head,
    "commits_past.they_are_what_only_to_comes_from": past_is_what_only_to_has,
    "commits_past.each_comes_once": past_once,
    "commits_past.the_oldest_come_first": past_oldest_first,
    "first_parents": first_parents_past,
    "is_patch_of.a_text_is_of_one_list": patches_differ,
    "is_patch_of.only_no_file_writes_nothing": patch_of_nothing,
    "switch_keeps_edits": lambda repo: keeps_edit(repo, "switch", "-q", "to"),
    "two_way_checkout_keeps_edits":
        lambda repo: keeps_edit(repo, "read-tree", "-m", "-u", "HEAD", "refs/heads/to"),
    "update_ref.u_expected_old": one_ref_moves,
    "update_refs.u_all_or_none": two_refs_move,
    "trailers": trailers_are_trimmed,
    "worktree_root": root_is_nearest,
    "gitdir_of": gitdir_only_of_a_file,
    "linked_common_dir": common_dir_of_linked,
    "common_root": root_of_common,
}


def main():
    ask = FACTS[sys.argv[1]]
    with tempfile.TemporaryDirectory(prefix="fair-probe-") as root:
        try:
            ask(Repo(root))
        except Departs as why:
            print(f"git departs from it: {why}")
            return
    print("holds")


if __name__ == "__main__":
    main()

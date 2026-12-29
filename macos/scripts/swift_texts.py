"""Finds string literals and calls of `L("key", …)` in Swift code. Understands comments, raw and multi-line strings, and
code inside of strings; everything else is just names and punctuation."""

from __future__ import annotations

import re
from dataclasses import dataclass, field

BLANK = re.compile(r"\s+|//[^\n]*")
NAME = re.compile(r"[^\W\d]\w*")
QUOTE = re.compile(r'(#*)("""|")')
COMMENT = re.compile(r"/\*|\*/")


@dataclass
class Token:
    # "name", "text" or the character of a punctuation mark
    kind: str
    line: int
    name: str = ""
    # The pieces of a string literal between its interpolations, and the code of those.
    pieces: list[str] = field(default_factory=list)
    code: list[list[Token]] = field(default_factory=list)

    @property
    def pattern(self) -> str:
        """A regular expression for everything the literal can become. What is filled in is one part of a key."""
        return "[^.]+".join(re.escape(piece) for piece in self.pieces)


@dataclass
class Call:
    line: int
    # Each is a regular expression; more than one when the call chooses between literals.
    keys: list[str]
    argument_count: int


class Reader:
    def __init__(self, source: str):
        self.source = source
        self.position = 0
        self.line = 1

    def take(self, count: int) -> str:
        taken = self.source[self.position:self.position + count]
        self.position += len(taken)
        self.line += taken.count("\n")
        return taken

    def tokens(self, is_interpolation: bool = False) -> list[Token]:
        found: list[Token] = []
        depth = 0
        while self.position < len(self.source):
            line = self.line
            if blank := BLANK.match(self.source, self.position):
                self.take(len(blank.group()))
            elif self.source.startswith("/*", self.position):
                self.skip_comment()
            elif quote := QUOTE.match(self.source, self.position):
                found.append(self.text(quote))
            elif name := NAME.match(self.source, self.position):
                found.append(Token("name", line, name=self.take(len(name.group()))))
            else:
                mark = self.take(1)
                if mark == ")" and depth == 0 and is_interpolation:
                    break
                depth += {"(": 1, ")": -1}.get(mark, 0)
                found.append(Token(mark, line))
        return found

    def skip_comment(self) -> None:
        depth = 0
        while mark := COMMENT.search(self.source, self.position):
            self.take(mark.end() - self.position)
            depth += 1 if mark.group() == "/*" else -1
            if depth == 0:
                return
        self.take(len(self.source))

    def text(self, quote: re.Match) -> Token:
        token = Token("text", self.line, pieces=[""])
        hashes, quotes = quote.groups()
        end, escape = quotes + hashes, "\\" + hashes
        self.take(len(quote.group()))
        while self.position < len(self.source):
            if self.source.startswith(end, self.position):
                self.take(len(end))
                break
            if self.source.startswith(escape, self.position):
                self.take(len(escape))
                mark = self.take(1)
                if mark == "(":
                    token.code.append(self.tokens(is_interpolation=True))
                    token.pieces.append("")
                else:
                    token.pieces[-1] += mark
            else:
                token.pieces[-1] += self.take(1)
        return token


def literals(tokens: list[Token]):
    """Every string literal, including those in code inside of other literals."""
    for token in tokens:
        if token.kind == "text":
            yield token
            for code in token.code:
                yield from literals(code)


def calls(tokens: list[Token]):
    """Every call of the function `L`."""
    for index, token in enumerate(tokens):
        for code in token.code:
            yield from calls(code)
        before = tokens[index - 1] if index else None
        is_call = token.name == "L" and index + 1 < len(tokens) and tokens[index + 1].kind == "("
        if is_call and not (before and (before.kind == "." or before.name == "func")):
            first, *others = arguments(tokens, index + 2)
            yield Call(token.line, keys(first), len(others))


def arguments(tokens: list[Token], start: int) -> list[list[Token]]:
    found: list[list[Token]] = [[]]
    depth = 0
    for token in tokens[start:]:
        if token.kind in ")]}":
            if depth == 0:
                break
            depth -= 1
        elif token.kind in "([{":
            depth += 1
        if token.kind == "," and depth == 0:
            found.append([])
        else:
            found[-1].append(token)
    return found


def keys(argument: list[Token]) -> list[str]:
    texts = [token for token in argument if token.kind == "text"]
    if texts and any(token.kind == "+" for token in argument):
        # Put together from pieces: whatever is not a literal can be anything.
        pattern = ""
        for token in argument:
            if token.kind == "text":
                pattern += token.pattern
            elif not pattern.endswith(".+"):
                pattern += ".+"
        return [pattern]
    return [token.pattern for token in texts]

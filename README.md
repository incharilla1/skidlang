# skidlang

```
import skid;

skid() {
    original x = 5;
    skidable y = 10;
    pasted z = y;
    leak(z);
    leak(credits(z));
    leak(ispasted(z));
    z = z + 1;
    leak(ispasted(z));
    pasted w = x;
}
```

```
10
y
true
false
line 12: x isn't skidable. write your own code.
```

meme language i made in rust

## install

```
git clone https://github.com/incharilla1/skidlang
cd skidlang
cargo install --path .
skid examples/pasted.skid
```

## docs

| | |
|---|---|
| `import skid;` | stdlib |
| `skid() { }` | main function |
| `original` | variable, can't be pasted |
| `skidable` | variable, can be pasted |
| `pasted` | copy of another variable, turns skidable if you edit it |
| `if` `else` `while` | same as other languages |
| `true` `false` | bools |
| `leak(x)` | print |
| `isskidable(x)` | true if x can be pasted |
| `ispasted(x)` | true if x is pasted |
| `credits(x)` | where x was pasted from, `"me"` if it wasn't |
| `source()` | source code of the program |

quine:

```
import skid;

skid() {
    leak(source());
}
```

no tests because a skid doesnt need to test. skid does what skid wants.

MIT license

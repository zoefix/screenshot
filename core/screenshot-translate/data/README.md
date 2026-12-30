# Dictionaries for Chinese

The tables in this folder come from [OpenCC](https://github.com/BYVoid/OpenCC), version 1.4.2, by Carbo Kuo and
contributors, under the Apache License 2.0 in `LICENSE`. They have been changed: `generate.py` leaves out notes and
second choices, adds the words that OpenCC itself derives from other dictionaries, and writes them in the form below.

```
python3 generate.py <folder with the sources of OpenCC>
```

## Form

One text for each dictionary, which the program searches as it is, without unpacking it into memory:

- Each line starts with the first character of its keys and a tab. Then come the entries, with a space between them.
- An entry is the rest of a key, an equals sign and the value: `头<tab>发=頭髮` turns 头发 into 頭髮.
- The value is missing when it is what the characters of the key become one by one.
- Everything is sorted by the keys. Lines end before they are longer than 128 bytes, and the next one goes on with the
  same character, so a search never has far to go.

## Left out

- The compatibility characters U+F900 to U+FAFF, which hardly any text contains.
- Simplified forms that OpenCC marks as missing from most fonts. Those characters stay traditional.

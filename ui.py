# ui.py find IMAGE WORDS...   -> "x y" of the words' centre, by OCR
# ui.py score WANT GOT       -> share of WANT's words found in GOT, in order
import sys, re, subprocess, difflib
def norm(s):
    s = re.sub(r"[^a-z0-9 ]", " ", s.lower().replace("mr.", "mister").replace("mr ", "mister "))
    return s.split()
if sys.argv[1] == "score":
    a, b = norm(sys.argv[2]), norm(sys.argv[3])
    print(round(100 * sum(m.size for m in difflib.SequenceMatcher(None, a, b, False).get_matching_blocks()) / max(1, len(a))))
    sys.exit()
if sys.argv[1] == "run": # the most words of WANT in a row in GOT
    a, b = norm(sys.argv[2]), norm(sys.argv[3])
    print(difflib.SequenceMatcher(None, a, b, False).find_longest_match(0, len(a), 0, len(b)).size); sys.exit()
if sys.argv[1] == "text":
    subprocess.run(["convert", sys.argv[2], "-colorspace", "Gray", "-resize", "300%", "/tmp/ui-text.png"], check=True)
    print(subprocess.run(["tesseract", "/tmp/ui-text.png", "-", "--psm", "11"], capture_output=True, text=True).stdout); sys.exit()
img, want = sys.argv[2], norm(" ".join(sys.argv[3:]))
for extra in ([], ["-negate"]):
    big = "/tmp/ui-big.png"
    subprocess.run(["convert", img, "-colorspace", "Gray", "-resize", "300%", *extra, big], check=True)
    for psm in ("11", "6", "3"):
        out = subprocess.run(["tesseract", big, "-", "--psm", psm, "tsv"], capture_output=True, text=True).stdout
        ws = []
        for l in out.splitlines()[1:]:
            c = l.split("\t")
            if len(c) == 12 and c[11].strip():
                for w in norm(c[11]): ws.append((w, *map(int, c[6:10])))
        for i in range(len(ws) - len(want) + 1):
            if [w[0] for w in ws[i:i + len(want)]] == want:
                f, l = ws[i], ws[i + len(want) - 1]
                print((f[1] + l[1] + l[3]) // 6, (f[2] + l[2] + l[4]) // 6); sys.exit()
sys.exit(1)

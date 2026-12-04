"""Generate JSONL in four independently reproducible families."""
from datetime import datetime, timedelta, timezone
import json
import math
import random
import struct

def dump(case):
    return json.dumps(case, ensure_ascii=True, separators=(",", ":"))

def call(group, name, *args, now=None):
    case = dict(group=group, fn=name, args=args)
    if now is not None:
        case["now"] = now
    return case

def fl(n):
    return dict(t="float", bits=struct.pack(">d", n).hex(),
                v="NAN" if math.isnan(n) else ("INF" if n > 0 else "-INF") if math.isinf(n) else repr(n))

def mp(pairs):
    return dict(t="map", v=list(pairs))

BOUNDARY_INTS = [-(1<<63), -(1<<63)+1, -(1<<53)-1, -999, -1, 0, 1, 2, 9, 10, 99, 100,
                 999, 1000, 1023, 1024, (1<<31)-1, 1<<31, 1<<53, (1<<53)+1, (1<<63)-2, (1<<63)-1]
BOUNDARY_FLOATS = [0., -0., math.nan, math.inf, -math.inf, 2.**-1074, -2.**-1074, 2.**-1022,
                   2.**53-1, 2.**53, 2.**63, 1.7976931348623157e308, .5, 1.005, -1.005]
WS = ["", " ", "\t\r", "\v", "\f", "\n\t"]
ODD_STR = ["", "0", "00", "0e1", "+0", "-0", "-0e1", "001", "0x12", "2..5", "00.7",
           "1e", "1e+", "1e-500", "1e500", "NAN", "INF", "∞", "-∞", "NaN", "nan", "1,23",
           "1,234.50", "1\u202f234.50", "1\xa0234", "١٢٣.٤", "1\x00", "\xa01", "- 12",
           "9223372036854775808", "-9223372036854775809", "2.2250738585072014e-308"]

def random_float(r):
    k = r.randrange(5)
    if k == 0:
        n = r.choice(BOUNDARY_FLOATS)
    elif k == 1:
        n = struct.unpack(">d", r.getrandbits(64).to_bytes(8, "big"))[0]
    elif k == 2:
        n = r.uniform(-1e8, 1e8)
    else:
        n = r.choice([-1, 1]) * (r.randrange(0, 10000) + 0.5) * 10. ** r.randint(-18, 15)
        if k == 3:
            n = math.nextafter(n, r.choice([math.inf, -math.inf]))
    return n

def number(r, finite=False, narrow=False):
    if r.randrange(3) == 0:
        return r.choice(BOUNDARY_INTS) if r.randrange(3) == 0 else r.randint(-10**10, 10**10)
    n = random_float(r)
    if finite and not math.isfinite(n) or narrow and not (abs(n) < 10**18):
        n = r.uniform(-10**14, 10**14)
    return fl(n)

def numeric_text(r, odd=False):
    if odd and r.randrange(3) == 0:
        return r.choice(ODD_STR)
    base = r.choice([str(r.choice(BOUNDARY_INTS)), str(r.getrandbits(r.randint(1, 80))),
                     f"{r.randint(0, 999)}.{r.randint(0, 999):03d}", ".0", "0.5", "0"])
    sign = r.choice(["", "+", "-"]) if not base.startswith("-") else ""
    exp = r.choice(["", "", "e"+str(r.randint(-330, 330)), "E+" + str(r.randrange(400))])
    return r.choice(WS)+sign+base+exp+r.choice(WS)

LOCALES = "en en_US en_GB en_AU en_CA en_IN ar ar_EG fr de es ja zh_Hans ru am hi bn ne fa th tr uk id sv ka sr_Latn".split()
EN = LOCALES[:6]
CURRENCIES = "USD EUR JPY TWD XAF EGP KWD MGA INR CHF BHD CLF XXX BTC ZZZ".split()

def gen_numbers(r, i):
    k = i % 23
    n = number(r)
    p = r.randint(0, 18)
    mx = r.choice([p, None])
    if k == 0:
        return call("php", "round", n, r.randint(-26, 26))
    if k in (1, 2):
        return call("php", "number_format", n, r.randint(-20, 20), r.choice([".", "", "·"]), r.choice([",", "", "\u202f"]))
    if k == 3:
        return call("php", "echo", n)
    if k == 4:
        return call("value", "numeric", numeric_text(r, True))
    if k in (5, 6, 7):
        a = numeric_text(r, True) if r.randrange(2) else r.choice(["", " ", "+1", "+NaN", "-NaN", "1.2e3x", "−1", "1,234.0", " 12\u00a0", "12,34", "0.0.1", "1e9", "1,2e2"])
        return call("number_ext", ["parse_int","parse_float","parse"][k-5], a, *([r.choice([1,2,3])] if k == 7 else []))
    if k in (8, 9):
        return call("number_ext", ["format", "percentage"][k-8], n, p, mx, r.choice(LOCALES))
    if k == 10:
        return call("number_ext", "currency", n, r.choice(CURRENCIES), r.choice(LOCALES), r.choice([None,p]), r.choice(CURRENCIES))
    if k in (11, 12):
        return call("number_ext", ["spell", "spell_ordinal"][k-11], number(r, narrow=True),
                    *([None, None, r.choice(EN)] if k == 11 else [r.choice(EN)]))
    if k in (13, 14):
        # INF would recurse forever in the Laravel file-size/abbreviation scaling loop.
        return call("number", ["file_size", "abbreviate"][k-13], number(r, finite=True), p, mx)
    if k == 15:
        return call("number", "for_humans", number(r, finite=True), p, mx, r.choice([True,False]))
    if k in (16, 17):
        return call("number", ["ordinal", "trim"][k-16], n)
    if k == 18:
        return call("number", "clamp", n, r.choice(BOUNDARY_INTS), r.choice(BOUNDARY_INTS))
    if k == 19:
        return call("number", "pairs", r.choice([r.randint(-30, 30), fl(r.uniform(-30,30))]),
                    r.choice([1,2,3, fl(0.1), fl(0.5), fl(2.5)]), r.randint(-30,0), r.randint(-5,5))
    if k in (20, 21):
        # Laravel Number requires weak numeric parameter coercion; avoid overflowing numeric strings here.
        ns = r.choice(WS) + str(r.randint(-1000,1000)) + r.choice(["","e+18","e-18",".005"]) + r.choice(WS)
        return call("number", ["format","percentage"][k-20], ns, p, mx)
    return call("number", "currency", n, r.choice(CURRENCIES), p)

TEXT_ATOMS = ["a","b","Z","ß","ẞ","İ","I","ı","Σ","σ","ς","Ɤ","Ᲊ","ᾀ","é","e\u0301","\u0301","\u0345",
              "क","ः","ি","字","中","𠀀","ⳙ","᠎","\ufeff","\u200b","\u200d","\u200c","\u202e",
              "م","שׁ","🇧🇪","👍🏾","👩\u200d🔬","🏳️\u200d🌈","🫯","\ufe0f","\xa0","\u202f","\u3000","\u0085",
              "\u2028","\u2029","\u001c","\x00","\x7f","\x01","\r","\n","\r\n","\t","\v","\f"," ","   ",
              "-","_","@","&","<",">","\"","'","\\","0","1","12",".","’","&apos;","&amp;"]
BLOCKS = [(0x20,0x7f),(0xa0,0x2ff),(0x300,0x36f),(0x370,0x52f),(0x590,0x8ff),(0x900,0x109f),
          (0x1d00,0x1fff),(0x2000,0x206f),(0x3000,0x30ff),(0x3400,0x9fff),(0xac00,0xd7af),
          (0xe000,0xf8ff),(0x10000,0x115ff),(0x16e00,0x16fff),(0x1d400,0x1d7ff),(0x1f000,0x1faff),
          (0x20000,0x323af),(0xe0000,0xe01ff),(0x100000,0x10ffff)]
PATOMS = ["", "-", "_", ".", "+", "|", "\n", "\r\n", " ", "\x00", "\u202f", "©", "界", "👩\u200d🔬", "ab", "$", "\\"]

def scalar(r):
    return chr(r.randint(*r.choice(BLOCKS)))

def atom(r):
    return r.choice(TEXT_ATOMS) if r.randrange(5) else scalar(r)

def string(r, long=True):
    size = r.choice([0,1,1,2,3,4,8,16,32,64] + ([128,512,4096] if long and r.randrange(80) == 0 else []))
    k = r.randrange(4)
    if k == 0:
        return "".join(r.choices(" AabcXyz019-_,&'\t\n", k=size))
    if k == 1:
        return r.choice(PATOMS).join("".join(atom(r) for _ in range(r.randint(0,5))) for _ in range(min(size,20)))
    if k == 2:
        return "".join(atom(r) for _ in range(size))
    return "".join(scalar(r) for _ in range(size))

ENTITIES = ["&lt;", "&AMP;", "&apos;", "&apos", "&#x27;", "&#39;", "&#x0;", "&#x80;", "&#13;", "&#xD800;",
            "&#x110000;", "&#x10FFFF;", "&#xFDD0;", "&NotEqualTilde;", "&acE;", "&Tab;", "&NewLine;", "&nonsense;", "&", "&#00065;"]
MASKS = ["", " ", "a..z", "z..a", "\x00..\x1f", "©", "界", "\u0345", "a..", "..z", "..", "a...z", "ab..a", ".a..", "@..💡"]
REGEX = [r"/\p{Lu}/u",r"/\p{Greek}/u",r"/\p{Greek}/",r"/\p{Latin}/",r"/\w+/u",r"/\s+/u",r"/\p{Scx=Greek}/u",
         r"/\p{L}/u",r"/\p{L}/",r"/.*?/us",r"/(a|)/u",r"/(.)(.)?/u",r"/^./m",r"/\X/u",r"/Ᲊ/iu",
         r"/(?<word>\p{L}+)(\d*)/u",r"/[\x00-\x7f]+/",r"/a*|x/u",r"/\b/u"]

def gen_strings(r, i):
    k = i % 38
    s = string(r)
    a, b = r.choice(PATOMS), r.choice(PATOMS)
    n = r.randint(-5, 50)
    if k == 0:
        sep = r.choice(["", "-", "-", "_", ".", "--", ":", " ", "©", "💡", "\\"])
        lang = r.choice([None, "en", "en", "de", "tr", "ru", "uk"])
        return call("str_ascii", "slug", s, sep, lang,
                    [["@", "at"]] if r.randrange(3) else [[r.choice(["@", "&", "東京", ""]), b]])
    if k == 1:
        return call("str_ascii", "ascii", s, r.choice(["en","de","tr","ru","uk","bg","el","fr","ar","he","zh","ja","x"]))
    if 2 <= k < 7:
        fn = ["limit","limit_with","limit_preserve_words","words","words_with"][k-2]
        return call("str_case", fn, s, r.choice([0, 1, 2, max(0,n)]), *([a] if k in (3,4,6) else []))
    if 7 <= k < 12:
        return call("str_case", ["headline","title","ucsplit","upper","lower"][k-7], s)
    if 12 <= k < 15:
        if k == 14:
            s = r.choice(["aaa bbbb ccc", "abc!abc","ééé\n", "a a  a   a", "  a bb \t c ", s])
        return call("php_strings", ["str_pad","mb_str_pad","wordwrap"][k-12], s, n, a,
                    r.randrange(-1,4) if k != 14 else bool(r.randrange(2)))
    if 15 <= k < 18:
        m = r.choice(MASKS) if r.randrange(2) else string(r, False)
        s = r.choice(["a", "z", ".", "a.", "©", "\x00", a]) + s + r.choice(["..", "a", "z", "©", b])
        return call(r.choice(["php_strings","str_transform"]), ["trim","ltrim","rtrim"][k-15], s, m)
    if k == 18:
        m = mp((r.choice([a,b,"a","a"+b,"","ab","_","0",-1,0]), r.choice([a,b,None,False,4]))
               for _ in range(r.randrange(7)))
        return call("php_strings","strtr", s + a + b, m)
    if k in (19,20):
        subject = r.choice([s+a+b, [s+a+b, 0, None, False], mp([(0,s),(a,s+a+b),(-2,3)])])
        return call("php_strings",["str_replace","str_ireplace"][k-19],
                    r.choice([a,[a,"b",b,"","é"]]),r.choice([b,[a,None,b]]),subject)
    if 21 <= k < 25:
        s = "".join(r.choices(ENTITIES+[s,b],k=r.randrange(1,7)))
        flags = r.randrange(64)
        fn = ["htmlspecialchars","htmlspecialchars_decode","html_entity_decode","htmlentities"][k-21]
        if k in (21,24):
            return call("php_strings", fn, s, flags, "UTF-8", bool(r.randrange(2)))
        return call("php_strings", fn, s, flags)
    if 25 <= k < 29:
        return call("php_strings", ["mb_strimwidth","str_word_count","strip_tags","explode"][k-25],
                    *[(s,n,r.randint(-10,30),b),(s,r.choice(MASKS)),
                      (r.choice(["<a\x00 x>", "<?x?>", "<!--", "<b", "<1", "<<!-->", "<x foo='"]) + s + ">'", r.choice(["<a><b>", ["a","b"], None])),
                      (a,s,n)][k-25])
    if 29 <= k < 34:
        return call("str_transform", ["camel","snake","squish","deduplicate","numbers"][k-29], s,
                    *([a] if k == 30 else [[a,b]] if k == 32 else []))
    p = r.choice(REGEX)
    s += r.choice(["Ɤ","ᲊ","·","η","a1","abc","𐵐",""])
    if k in (34,35,36):
        return call("str_pattern", ["is_match","match_first","match_all"][k-34], p, s)
    return call("str_pattern","replace_matches",p,r.choice(["$0$1","\\1","\\\\$1","X",a,b]),s,r.randint(-1,4))

KEYS = [0, "0", 1, "1", -1, "-1", -2, "01", "+1", " 0", "", "00", "-0", "1e0", (1<<63)-1,
        str((1<<63)-1), str(1<<63), -(1<<63), str(-(1<<63)), "a", "é", "x\u2028", "\x00"]
def value(r, depth=0):
    k = r.randrange(10 if depth < 3 else 7)
    if k == 0: return r.choice([None, True, False])
    if k == 1: return r.choice(BOUNDARY_INTS)
    if k == 2: return r.randint(-(1<<63),(1<<63)-1)
    if k == 3: return fl(random_float(r))
    if k == 4: return numeric_text(r, True)
    if k == 5: return r.choice(ODD_STR)
    if k == 6: return r.choice([string(r,False), "</&\"'\u2028\u2029\u202f"])
    if k == 7: return [value(r,depth+1) for _ in range(r.randrange(4))]
    return mp((r.choice(KEYS),value(r,depth+1)) for _ in range(r.randrange(5)))

def gen_values(r, i):
    k = i % 18
    a = value(r)
    if k <= 4:
        return call("php_values",["intval","floatval","boolval","strval","echo"][k],a)
    if k in (5,6,7):
        b = value(r) if k == 5 else a
        if k == 7 and isinstance(a,dict) and a.get("t") == "map":
            b = mp(reversed(a["v"]))
        # loose_eq_self is the same PHP zval on both sides; a cloned input exercises recursive comparison.
        return call("php_values","loose_eq" if k != 6 else "loose_eq_self",a,*([b] if k != 6 else []))
    if k in (8,9,10):
        if k == 9: a = mp([(r.choice(KEYS),a),("z",value(r)),(r.choice(KEYS),value(r))])
        if k == 10: a = [a,value(r),fl(random_float(r))]
        flags = sum(bit for bit in (1,2,4,8,64,128,256,1024) if r.randrange(2))
        return call("php_json","json_encode",a,flags)
    if k in (11,12,13):
        if not (isinstance(a,list) or isinstance(a,dict) and a.get("t") == "map"):
            a = mp([(r.choice(KEYS),a),(r.choice(KEYS),value(r))])
        fn = ["array_append","array_values","filter_append"][k-11]
        return call("php_values",fn,a,*([value(r)] if k != 12 else []))
    # Specify capped widths/precisions so unintended giant allocations are never a fuzz-input artefact.
    f = r.choice(["", "a:", "é· ", "%%", " ", "\x00"])
    count = r.randint(1,3)
    vals = [a] + [value(r) for _ in range(count)]
    for j in range(count):
        spec = r.choice("bcdeEfFgGhHosuxX")
        pos = r.choice(["","",f"{r.randint(1,len(vals))}$"])
        flags = r.choice(["","-","+","0"," ","'+","'é","'_", "-0","+-0","++","000"])
        width = r.choice(["","0","1",str(r.randint(2,32))])
        precision = r.choice(["","",".",".0",f".{r.randint(1,26)}"])
        f += "%"+pos+flags+width+precision+spec+r.choice([""," ","|"])
    return call("php_sprintf","sprintf_bytes",f,*vals)

PHP_TOKENS = list("dDjlNSwzWFmMntLoXxYyaABgGhHisuv eIOPpTZcrU") + ["\\Z","\\","⏱","\x00","\\é","\n"]
ISO_TOKENS = """Y YY YYYY YYYYY YYYYYY Q Qo M MM MMM MMMM Mo D DD Do DDD DDDD DDDo d dd ddd dddd do e E w ww wo W WW Wo gggg GGGG H HH h hh k kk Hmm Hmmss hmm hmmss m mm s ss S SS SSS SSSS SSSSSSSSS A a z zz Z ZZ X x OY OM OD OH Oh Om Os L LL LLL LLLL l ll lll llll LT LTS [literal] [] [é]""".split()
DATE_LOCALES = "en en_GB de de_CH nl fr fr_CA es ar he fa hi ja ru zh_CN tr uk sv th cs".split()
EPOCH = datetime(1970,1,1,tzinfo=timezone.utc)

def tagged_date(dt, zone):
    return dict(t="date", v=dt.isoformat(timespec="microseconds").replace("+00:00","Z")+"["+zone+"]")

def date_input(r, zones, transitions, wide=True):
    if transitions and r.randrange(5) == 0:
        zone, seconds = r.choice(transitions)
        dt = EPOCH + timedelta(seconds=int(seconds)+r.choice([-86400,-3600,-60,-1,0,1,60,3600,86400]),
                               microseconds=r.choice([0,1,500000,999999]))
        return dt,zone
    if r.randrange(2) == 0 or not wide:
        year = r.choice([1880, 1900,1969,1970,2000,2024,2038,2100,r.randint(1850,2100)])
    else:
        year = r.choice([1,2,4,99,100,999,9998,9999,r.randint(1,9999)])
    dt = datetime(year,r.randint(1,12),r.randint(2,27),r.randrange(24),r.randrange(60),r.randrange(60),
                  r.choice([0,1,500000,999999,r.randrange(1000000)]),tzinfo=timezone.utc)
    return dt,r.choice(zones)

def gen_dates(r, i, zones, transitions):
    k = i % 20
    dt,zone = date_input(r,zones,transitions,k < 11)
    a = tagged_date(dt,zone)
    if k <= 3:
        fmt = r.choice(["".join(r.choices(PHP_TOKENS,k=r.randint(1,18))), "Y-m-d H:i:s.u", "o-W-N", "T|I|O|Z|e", "\\", "Y\x00m", "D c r X x U"])
        return call("carbon_format","format",a,fmt)
    if k in (4,5):
        return call("carbon_format",r.choice(["to_iso8601_string","to_iso_string","to_cookie_string","to_rfc2822_string"]),a)
    if 6 <= k < 11:
        delim = r.choice(["", " "," | ","-"])
        fmt = delim.join(r.choices(ISO_TOKENS,k=r.randint(1,9)))
        return call("carbon_locale","iso_format",r.choice(DATE_LOCALES),a,fmt)
    # Use short and long differences, with biases around DST, unit carries and month/year rollover.
    shift = r.choice([0,1,59,60,61,89,90,3599,3600,86399,86400,86401,2*86400,7*86400,28*86400,
                      30*86400,31*86400,365*86400,r.randrange(86400*400),r.randrange(86400*365*20)])
    other = tagged_date(dt+timedelta(seconds=shift*r.choice([-1,1]), microseconds=r.choice([0,0,1,-1,500000])),
                        zone if r.randrange(6) else r.choice(zones))
    if k == 19:
        return call("carbon_calendar","is_same_unit",a,other,r.choice(["year","month","day","hour","minute","second"]))
    if k == 18:
        return call("carbon_locale","diff_for_humans_in",r.choice(DATE_LOCALES),a,other)
    opts = [("parts",r.randint(-2,8)),("short",bool(r.randrange(2))),("aUnit",bool(r.randrange(2))),
            ("syntax",r.randrange(4)),("options",r.randrange(256)),
            ("minimumUnit",r.choice(["second","minute","hour","day","week","month","year","microsecond"])),
            ("join",r.choice([True,False," // ",["; "," and "]])),
            ("skip",r.choice(["second","day","week",["second","minute"],["month","week"]]))]
    opts = [(key,val) for key,val in opts if r.randrange(3) != 0]
    if k == 17:
        return call("carbon_diff","diff_for_humans",a,mp(opts),now=other["v"].split("[")[0])
    if k == 16:
        return call("carbon_diff","diff_for_humans",a,other)
    return call("carbon_diff","diff_for_humans",a,other,mp(opts))

FAMILIES = {
    "numbers": gen_numbers,
    "strings": gen_strings,
    "dates": gen_dates,
    "values": gen_values,
}


def generate(family, seed, count, zones, transitions):
    rng = random.Random(seed)
    generator = FAMILIES[family]
    for index in range(count):
        yield generator(rng, index, zones, transitions) if family == "dates" else generator(rng, index)

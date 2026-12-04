"""Shrink actionable differences within a fixed replay budget."""

import re
from generate import dump


def smaller_seq(s):
    if len(s)==0:
        return
    yield s[:0]
    for width in dict.fromkeys((len(s)//2, len(s)//3, 32, 16, 8, 4, 2, 1)):
        if not 0 < width < len(s): continue
        for i in range(0,len(s),width):
            yield s[:i]+s[i+width:]

def datestr(s):
    m=re.match(r'(.*?)(?:\.(\d+))?Z(\[.*\])?$',s)
    if not m: return
    stem, fraction, zone=m.groups()
    zone=zone or ''
    if fraction:
        f=fraction.rstrip('0')
        for v in dict.fromkeys(['',f,f[:1],f[:2],f[:3],"000001"]):
            if v!=fraction:
                yield stem+('.'+v if v else '')+'Z'+zone

def mutations(c):
    group,fn,args=c["group"],c["fn"],c["args"]
    if "now" in c:
        for forced in datestr(c["now"]):
            yield {**c,"now":forced}
    for i,a in enumerate(args):
        vals=[]
        if isinstance(a,str):
            if not (group=="str_pattern" and i==0):
                vals=smaller_seq(a)
                if fn=="iso_format" and i==0:
                    vals=["en"]
        elif isinstance(a,int):
            vals=[0,1,-1,2,9007199254740993,-9007199254740993]
        elif isinstance(a,dict):
            if a["t"]=="date":
                vals=({"t":"date","v":v} for v in datestr(a["v"]))
            elif a["t"]=="map":
                vals=({"t":"map","v":v} for v in smaller_seq(a["v"]))
            elif a["t"]=="float" and a["v"]=="NAN":
                vals=[{"t":"float","v":"NAN"}]
        for v in vals:
            yield {**c,"args":[*args[:i],v,*args[i+1:]]}
    if fn=="slug" and len(args)==4:
        yield {**c,"args":args[:3]}
    if fn=="diff_for_humans" and len(args)>2:
        yield {**c,"args":args[:2]}
    if fn=="diff_for_humans" and "now" in c and len(args)>1:
        yield {**c,"args":args[:1]}

def reduce_case(case, php, rust, compare, classify, normalize, budget=64):
    while budget > 0:
        original_size = len(dump(case))
        for candidate in mutations(case):
            if len(dump(candidate)) >= original_size:
                continue
            if budget == 0:
                return case, php, rust
            budget -= 1
            new_php, new_rust = compare(candidate)
            if normalize(new_php) == normalize(new_rust) or classify(candidate, new_php, new_rust):
                continue
            if isinstance(new_rust, dict) and new_rust.get("harness") == "panic":
                continue
            if (type(new_php), type(new_rust)) != (type(php), type(rust)):
                continue
            case, php, rust = candidate, new_php, new_rust
            break
        else:
            break
    return case, php, rust

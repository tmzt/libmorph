#!/usr/bin/env bash
# Check a captured log of the `idle` example (examples/idle.rs) against the
# Done when of plan docs/design/20261213_01_FRAMES_ON_REQUEST_PLAN.md, step 6.
#
#   examples/android/idle_check.sh <log> --hz <rate> [--screencaps <dir>]
#
# <log> is the example's stderr on the desktop, or
# `adb logcat -s libmorph-idle -v raw` on Android: `idle t=<s> ev=...` lines
# and libmorph's `frames t=<s> ev=...` trace lines (anything before `idle t=`
# or `frames t=` on a line is ignored). --hz is the display's refresh rate
# (`adb shell dumpsys display | grep -i refresh` on the phone; the Mac's
# display settings).
#
# --screencaps <dir> holds `adb exec-out screencap` raw captures. The capture
# loop logs a line before each one, under the example's tag:
#
#   adb shell log -t libmorph-idle "idle t=0 ev=screencap file=<name>"
#   adb exec-out screencap > <dir>/<name>
#
# and the checker reads the frame tag's pixel (at the last `ev=layout`'s
# tag_x, tag_y) from each capture and compares it with the last drawn
# frame logged before that line, allowing one frame in flight either way.
#
# Prints PASS or FAIL for each condition, with the offending lines, and
# exits 1 if any condition fails. bash and awk, with od for the captures.
set -euo pipefail

usage() {
    echo "usage: $0 <log> --hz <rate> [--screencaps <dir>]" >&2
    exit 2
}

LOG="${1:-}"
[[ -n "$LOG" && -f "$LOG" ]] || usage
shift
HZ=""
CAPS=""
while [[ $# -gt 0 ]]; do
    case "$1" in
        --hz) HZ="${2:-}"; shift 2 ;;
        --screencaps) CAPS="${2:-}"; shift 2 ;;
        *) usage ;;
    esac
done
[[ -n "$HZ" ]] || usage

# The frame tag read from each capture: "<file> <tag>", or "<file> -1" when
# the capture cannot be read.
TAGS=""
if [[ -n "$CAPS" ]]; then
    [[ -d "$CAPS" ]] || { echo "error: no directory $CAPS" >&2; exit 2; }
    # file -> tag_x tag_y from the last layout line before its screencap line.
    while read -r file x y; do
        path="$CAPS/$file"
        tag=-1
        if [[ -f "$path" ]]; then
            read -r w h < <(od -An -tu4 -N 8 "$path")
            size=$(wc -c < "$path" | tr -d ' ')
            header=$(( size - w * h * 4 ))
            if [[ ( "$header" == 12 || "$header" == 16 ) && "$x" -lt "$w" && "$y" -lt "$h" ]]; then
                offset=$(( header + (y * w + x) * 4 ))
                read -r r g b _ < <(od -An -tu1 -j "$offset" -N 4 "$path")
                tag=$(awk -v r="$r" -v g="$g" -v b="$b" 'BEGIN {
                    split("0 36 73 109 146 182 219 255", L, " ")
                    n = split(r " " g " " b, c, " ")
                    tag = 0
                    for (i = 1; i <= 3; i++) {
                        best = 1; bd = 1e9
                        for (j = 1; j <= 8; j++) { d = c[i] - L[j]; if (d < 0) d = -d; if (d < bd) { bd = d; best = j } }
                        tag = tag * 8 + (best - 1)
                    }
                    print tag
                }')
            fi
        fi
        TAGS+="$file $tag"$'\n'
    done < <(awk '
        { line = $0; i = index(line, "idle t="); if (!i) next; line = substr(line, i) }
        line ~ / ev=layout / { for (k = 1; k <= split(line, f, " "); k++) { split(f[k], kv, "="); if (kv[1] == "tag_x") x = kv[2]; if (kv[1] == "tag_y") y = kv[2] } }
        line ~ / ev=screencap / { for (k = 1; k <= split(line, f, " "); k++) { split(f[k], kv, "="); if (kv[1] == "file") print kv[2], x + 0, y + 0 } }
    ' "$LOG")
fi

IDLE_TAGS="$TAGS" awk -v hz="$HZ" -v caps="${CAPS:+1}" '
function val(key,    k, kv) {
    for (k = 1; k <= nf; k++) { split(F[k], kv, "="); if (kv[1] == key) return kv[2] }
    return ""
}
function fail(cond, msg) { bad[cond] = bad[cond] msg "\n"; nbad[cond]++ }
# The tags read from the captures, "<file> <tag>" a line.
BEGIN {
    n = split(ENVIRON["IDLE_TAGS"], T, "\n")
    for (k = 1; k <= n; k++) if (split(T[k], kv, " ") == 2) tagof[kv[1]] = kv[2]
}
{
    line = $0
    i = index(line, "idle t="); j = index(line, "frames t=")
    if (i) { src = "idle"; line = substr(line, i) }
    else if (j) { src = "frames"; line = substr(line, j) }
    else next
    nf = split(line, F, " ")
    t = substr(F[2], 3) + 0
    ev = val("ev")
    nlines++
    L[nlines] = line; LT[nlines] = t; LS[nlines] = src; LE[nlines] = ev
    if (src == "frames" && ev == "schedule") { sched[++nsched] = nlines; sec_busy[int(t)] = 1 }
    if (src == "frames" && ev == "lifecycle" && val("what") == "surface-created") { created[++ncreated] = t }
    if (src != "idle") next
    if (ev == "frame") {
        nfr++
        FR_line[nfr] = nlines; FR_n[nfr] = val("n"); FR_t[nfr] = t
        FR_target[nfr] = val("target") + 0; FR_actual[nfr] = val("actual") + 0
        FR_late[nfr] = val("late_ms") + 0; FR_served[nfr] = val("served")
        FR_coal[nfr] = val("coalesced") + 0; FR_anim[nfr] = val("anim") + 0
        FR_after[nfr] = val("after_skip") + 0; FR_status[nfr] = val("status")
        FR_tag[nfr] = val("tag") + 0
        # The timers logged since the last drawn frame are this frame'"'"'s.
        if (FR_status[nfr] == "drawn") {
            for (k = 1; k <= npend; k++) { TM_frame[pend[k]] = nfr }
            npend = 0
        }
    } else if (ev == "timer") {
        ntm++; TM_deadline[ntm] = val("deadline") + 0; TM_line[ntm] = nlines; pend[++npend] = ntm
        sec_busy[int(TM_deadline[ntm])] = 1
    } else if (ev == "skip") {
        skips[++nskip] = nlines; sec_busy[int(t)] = 1
    } else if (ev == "anim") {
        if (val("what") == "start") { anim_start = val("at") + 0; sec_busy[int(anim_start)] = 1 }
        else { anims[++nanim] = val("frames") + 0; anim_line[nanim] = nlines; sec_busy[int(t)] = 1; sec_busy[int(anim_start)] = 1 }
    } else if (ev == "summary") {
        nsum++; SUM_sec[nsum] = val("second") + 0; SUM_line[nsum] = nlines
    } else if (ev == "lifecycle") {
        life[++nlife] = nlines
    } else if (ev == "screencap") {
        shot[++nshot] = nlines; shot_file[nshot] = val("file")
    }
}
END {
    period = 1000.0 / hz
    if (nfr == 0) { print "FAIL no ev=frame lines: is this the idle example'"'"'s log?"; exit 1 }

    # 1. Between events, about 0 frames a second.
    cond = "idle"
    prev = 0
    for (f = 1; f <= nfr; f++) {
        ok = FR_served[f] != "none" || FR_anim[f] || FR_after[f] || FR_status[f] == "skipped" || f == 1
        if (!ok) {
            # A frame libmorph scheduled itself since the frame before.
            for (s = 1; s <= nsched; s++) if (sched[s] > prev && sched[s] < FR_line[f]) ok = 1
        }
        if (!ok) fail(cond, "  " L[FR_line[f]])
        prev = FR_line[f]
    }
    for (s = 1; s <= nsum; s++) {
        sec = SUM_sec[s]
        if (!(sec in sec_busy) && sec > 0) fail(cond, "  a summary for a second with no deadline, animation, skip or schedule: " L[SUM_line[s]])
    }
    report(cond, "between events, no frame but those a deadline, an animation, a skip or libmorph asked for")

    # 2. Every timer frame is at or after its deadline, and under one period plus 4 ms late.
    cond = "lateness"
    maxlate = -1e9; ntf = 0
    for (f = 1; f <= nfr; f++) {
        if (FR_served[f] == "none" || FR_status[f] != "drawn" || FR_after[f]) continue
        ntf++
        if (FR_late[f] > maxlate) maxlate = FR_late[f]
        if (FR_late[f] < -0.5 || FR_late[f] >= period + 4) fail(cond, "  " L[FR_line[f]])
    }
    report(cond, sprintf("timer frames late by [0, %.2f) ms: %d timer frames, the latest %.2f ms", period + 4, ntf, maxlate))

    # 3. Each deadline is drawn in the first frame whose target reaches it:
    # deadlines sharing a first vsync are one frame (coalesced), and none waits
    # for a later frame.
    cond = "coalescing"
    ncoal = 0
    for (f = 1; f <= nfr; f++) if (FR_status[f] == "drawn") ncoal += FR_coal[f]
    for (m = 1; m <= ntm; m++) {
        f = TM_frame[m]
        if (f == "" || FR_after[f]) continue
        for (g = f - 1; g >= 1; g--) {
            if (FR_status[g] != "drawn") continue
            if (FR_target[g] >= TM_deadline[m] + 0.0005) {
                fail(cond, sprintf("  deadline %.6f reached by frame %s (target %.6f) but drawn in frame %s", TM_deadline[m], FR_n[g], FR_target[g], FR_n[f]))
            }
            break
        }
    }
    report(cond, sprintf("%d deadlines in %d timer frames, %d coalesced", ntm, ntf, ncoal))

    # 4. Each animation runs at the display rate and stops.
    cond = "animation"
    want = hz * 0.5
    for (a = 1; a <= nanim; a++) {
        if (anims[a] < want * 0.9 || anims[a] > want * 1.1 + 1) fail(cond, sprintf("  %d frames, want %.0f: %s", anims[a], want, L[anim_line[a]]))
    }
    report(cond, sprintf("%d animations, each about %.0f frames", nanim, want))

    # 5. After every skip and every libmorph schedule, a drawn frame within
    # one period plus 4 ms (from the surface, if one came in between).
    cond = "follow"
    for (k = 1; k <= nskip + nsched; k++) {
        ln = k <= nskip ? skips[k] : sched[k - nskip]
        t0 = LT[ln]
        if (t0 < FR_t[1]) continue
        found = 0
        for (f = 1; f <= nfr; f++) {
            if (FR_line[f] <= ln || FR_status[f] != "drawn") continue
            start = t0
            for (c = 1; c <= ncreated; c++) if (created[c] > start && created[c] <= FR_actual[f]) start = created[c]
            gap = (FR_actual[f] - start) * 1000
            found = 1
            if (gap >= period + 4) fail(cond, sprintf("  %.2f ms after: %s", gap, L[ln]))
            break
        }
        if (!found) fail(cond, "  no drawn frame after: " L[ln])
    }
    report(cond, sprintf("%d skips and %d libmorph requests, each followed by a drawn frame within %.2f ms", nskip, nsched, period + 4))

    # 6. Lifecycle (by hand): each resume and resize is followed by a libmorph
    # schedule and a drawn frame.
    cond = "lifecycle"
    for (k = 1; k <= nlife; k++) {
        ln = life[k]
        if (L[ln] ~ /what=suspend/) continue
        sch = 0; drawn = 0
        for (m = ln + 1; m <= nlines && LT[m] <= LT[ln] + 1.0; m++) {
            if (LS[m] == "frames" && LE[m] == "schedule") sch = 1
            if (sch && LS[m] == "idle" && LE[m] == "frame" && L[m] ~ /status=drawn/) { drawn = 1; break }
        }
        if (!drawn) fail(cond, "  no libmorph request and drawn frame within 1 s of: " L[ln])
    }
    report(cond, sprintf("%d lifecycle events", nlife))

    # 7. The screen is never stale: each capture shows the last drawn frame.
    if (caps) {
        cond = "stale"
        for (k = 1; k <= nshot; k++) {
            ln = shot[k]; file = shot_file[k]
            tag = (file in tagof) ? tagof[file] : -1
            if (tag < 0) { fail(cond, "  capture unreadable: " file); continue }
            before = -1; before2 = -1; after = -1
            for (f = 1; f <= nfr; f++) {
                if (FR_status[f] != "drawn") continue
                if (FR_line[f] < ln) { before2 = before; before = FR_tag[f] }
                else { after = FR_tag[f]; break }
            }
            if (tag != before && tag != before2 && tag != after) fail(cond, sprintf("  %s shows tag %d; last drawn %d (before it %d, next %d)", file, tag, before, before2, after))
        }
        report(cond, sprintf("%d captures", nshot))
    }
    exit failed ? 1 : 0
}
function report(cond, what) {
    if (nbad[cond]) { printf "FAIL %s: %s\n%s", cond, what, bad[cond]; failed = 1 }
    else printf "PASS %s: %s\n", cond, what
}
' "$LOG"

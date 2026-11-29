class Eligibility {
    static boolean eligible(boolean p, boolean v, boolean g, boolean t, boolean r, boolean s, boolean q, boolean u) {
        return (((p & v & !g & !t) |
                (p & !v & g & !t) |
                (!p & v & g & !t) |
                (!p & !v & !g & t) |
                (p & !v & g & t) |
                (!p & v & g & t)) & ((r & s & !q & !u) |
                (r & !s & q & !u) |
                (!r & s & q & !u) |
                (!r & !s & !q & u) |
                (r & !s & q & u) |
                (!r & s & q & u)));
    }
}

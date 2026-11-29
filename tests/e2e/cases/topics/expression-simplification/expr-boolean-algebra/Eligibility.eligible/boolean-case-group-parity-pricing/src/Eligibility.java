class Eligibility {
    static boolean eligible(boolean p, boolean q, boolean r, boolean g, boolean s) {
        return (p & !q & !r & !g & !s)
            | (!p & q & !r & !g & !s)
            | (!p & !q & r & !g & !s)
            | (p & !q & r & !g & !s)
            | (p & q & r & !g & !s)
            | (!p & !q & !r & g & !s)
            | (p & !q & !r & g & !s)
            | (p & q & !r & g & !s)
            | (!p & !q & !r & !g & s)
            | (p & q & !r & !g & s)
            | (!p & q & r & !g & s)
            | (!p & q & !r & g & s)
            | (!p & !q & r & g & s)
            | (p & !q & r & g & s)
            | (!p & q & r & g & s)
            | (p & q & r & g & s);
    }
}

class Eligibility {
    static boolean eligible(boolean p, boolean q, boolean r, boolean g, boolean s) {
        return (p
                   ? (q
                         ? (r
                               ? (g ? (s ? true : true) : (s ? true : true))
                               : (g ? (s ? true : true) : (s ? true : false)))
                         : (r
                               ? (g ? (s ? true : true) : (s ? true : true))
                               : (g ? (s ? true : true) : (s ? true : false))))
                   : (q
                         ? (r
                               ? (g ? (s ? true : true) : (s ? true : true))
                               : (g ? (s ? true : true) : (s ? true : false)))
                         : (r
                               ? (g ? (s ? false : false) : (s ? false : false))
                               : (g ? (s ? false : false) : (s ? false : false)))));
    }
}

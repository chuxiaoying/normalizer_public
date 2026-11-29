class Eligibility {
    static boolean eligible(boolean p, boolean q, boolean r, boolean g, boolean s) {
        return (p
                   ? (q
                         ? (r
                               ? (g ? (s ? true : true) : (s ? true : true))
                               : (g ? (s ? true : true) : (s ? true : true)))
                         : (r
                               ? (g ? (s ? true : true) : (s ? true : true))
                               : (g ? (s ? false : false) : (s ? false : false))))
                   : (q
                         ? (r
                               ? (g ? (s ? true : false) : (s ? false : false))
                               : (g ? (s ? true : false) : (s ? false : false)))
                         : (r
                               ? (g ? (s ? true : false) : (s ? false : false))
                               : (g ? (s ? true : false) : (s ? false : false)))));
    }
}

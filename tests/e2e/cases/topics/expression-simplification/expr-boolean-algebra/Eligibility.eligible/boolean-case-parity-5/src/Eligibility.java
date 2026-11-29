class Eligibility {
    static boolean eligible(boolean p, boolean q, boolean r, boolean g, boolean s) {
        return (p
                   ? (q
                         ? (r
                               ? (g ? (s ? true : false) : (s ? false : true))
                               : (g ? (s ? false : true) : (s ? true : false)))
                         : (r
                               ? (g ? (s ? false : true) : (s ? true : false))
                               : (g ? (s ? true : false) : (s ? false : true))))
                   : (q
                         ? (r
                               ? (g ? (s ? false : true) : (s ? true : false))
                               : (g ? (s ? true : false) : (s ? false : true)))
                         : (r
                               ? (g ? (s ? true : false) : (s ? false : true))
                               : (g ? (s ? false : true) : (s ? true : false)))));
    }
}

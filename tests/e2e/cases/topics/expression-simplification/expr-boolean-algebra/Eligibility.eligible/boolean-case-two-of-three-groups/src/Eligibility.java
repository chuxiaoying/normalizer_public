class Eligibility {
    static boolean eligible(boolean p, boolean q, boolean r, boolean g, boolean s, boolean t) {
        return (p
                   ? (q
                         ? (r
                               ? (g
                                     ? (s ? (t ? true : true) : (t ? true : true))
                                     : (s ? (t ? true : true) : (t ? true : true)))
                               : (g
                                     ? (s ? (t ? true : true) : (t ? true : true))
                                     : (s ? (t ? true : true) : (t ? true : false))))
                         : (r
                               ? (g
                                     ? (s ? (t ? true : true) : (t ? true : true))
                                     : (s ? (t ? true : true) : (t ? true : false)))
                               : (g
                                     ? (s ? (t ? true : true) : (t ? true : true))
                                     : (s ? (t ? true : true) : (t ? true : false)))))
                   : (q
                         ? (r
                               ? (g
                                     ? (s ? (t ? true : true) : (t ? true : true))
                                     : (s ? (t ? true : true) : (t ? true : false)))
                               : (g
                                     ? (s ? (t ? false : false) : (t ? false : false))
                                     : (s ? (t ? false : false) : (t ? false : false))))
                         : (r
                               ? (g
                                     ? (s ? (t ? false : false) : (t ? false : false))
                                     : (s ? (t ? false : false) : (t ? false : false)))
                               : (g
                                     ? (s ? (t ? false : false) : (t ? false : false))
                                     : (s ? (t ? false : false) : (t ? false : false))))));
    }
}

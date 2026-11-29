class Eligibility {
    static boolean eligible(boolean p, boolean q, boolean r, boolean g, boolean s, boolean t) {
        return (p
                   ? (q
                         ? (r
                               ? (g
                                     ? (s ? (t ? false : true) : (t ? true : false))
                                     : (s ? (t ? true : false) : (t ? false : true)))
                               : (g
                                     ? (s ? (t ? true : false) : (t ? false : true))
                                     : (s ? (t ? false : true) : (t ? true : false))))
                         : (r
                               ? (g
                                     ? (s ? (t ? true : false) : (t ? false : true))
                                     : (s ? (t ? false : true) : (t ? true : false)))
                               : (g
                                     ? (s ? (t ? false : true) : (t ? true : false))
                                     : (s ? (t ? true : false) : (t ? false : true)))))
                   : (q
                         ? (r
                               ? (g
                                     ? (s ? (t ? true : false) : (t ? false : true))
                                     : (s ? (t ? false : true) : (t ? true : false)))
                               : (g
                                     ? (s ? (t ? false : true) : (t ? true : false))
                                     : (s ? (t ? true : false) : (t ? false : true))))
                         : (r
                               ? (g
                                     ? (s ? (t ? false : true) : (t ? true : false))
                                     : (s ? (t ? true : false) : (t ? false : true)))
                               : (g
                                     ? (s ? (t ? true : false) : (t ? false : true))
                                     : (s ? (t ? false : true) : (t ? true : false))))));
    }
}

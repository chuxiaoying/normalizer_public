class Eligibility {
    static boolean eligible(boolean p, boolean q, boolean r, boolean g) {
        return (p
                   ? (q
                         ? (r ? (g ? false : false) : (g ? false : true))
                         : (r ? (g ? true : true) : (g ? false : false)))
                   : (q
                         ? (r ? (g ? true : true) : (g ? false : false))
                         : (r ? (g ? false : false) : (g ? true : false))));
    }
}

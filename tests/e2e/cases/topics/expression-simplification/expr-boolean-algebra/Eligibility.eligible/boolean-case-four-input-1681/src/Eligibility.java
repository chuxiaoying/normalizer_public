class Eligibility {
    static boolean eligible(boolean p, boolean q, boolean r, boolean g) {
        return (p
                   ? (q
                         ? (r ? (g ? false : true) : (g ? false : false))
                         : (r ? (g ? false : false) : (g ? true : false)))
                   : (q
                         ? (r ? (g ? false : false) : (g ? true : false))
                         : (r ? (g ? true : false) : (g ? false : true))));
    }
}

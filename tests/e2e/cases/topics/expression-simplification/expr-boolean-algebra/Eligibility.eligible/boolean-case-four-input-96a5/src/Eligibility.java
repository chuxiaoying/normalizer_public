class Eligibility {
    static boolean eligible(boolean p, boolean q, boolean r, boolean g) {
        return (p
                   ? (q
                         ? (r ? (g ? true : true) : (g ? false : false))
                         : (r ? (g ? false : true) : (g ? true : false)))
                   : (q
                         ? (r ? (g ? false : false) : (g ? true : true))
                         : (r ? (g ? true : false) : (g ? false : true))));
    }
}

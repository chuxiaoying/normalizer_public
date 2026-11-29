class Eligibility {
    static boolean eligible(boolean p, boolean q, boolean r, boolean g) {
        return (p
                   ? (q
                         ? (r ? (g ? true : true) : (g ? true : false))
                         : (r ? (g ? true : true) : (g ? true : false)))
                   : (q
                         ? (r ? (g ? true : true) : (g ? true : false))
                         : (r ? (g ? false : false) : (g ? false : false))));
    }
}

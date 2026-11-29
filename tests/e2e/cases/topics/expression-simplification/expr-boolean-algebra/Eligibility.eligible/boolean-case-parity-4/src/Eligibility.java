class Eligibility {
    static boolean eligible(boolean p, boolean q, boolean r, boolean g) {
        return (p
                   ? (q
                         ? (r ? (g ? false : true) : (g ? true : false))
                         : (r ? (g ? true : false) : (g ? false : true)))
                   : (q
                         ? (r ? (g ? true : false) : (g ? false : true))
                         : (r ? (g ? false : true) : (g ? true : false))));
    }
}

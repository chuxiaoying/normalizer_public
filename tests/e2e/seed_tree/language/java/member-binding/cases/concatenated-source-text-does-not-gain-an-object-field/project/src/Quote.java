class Box {
    int units = 8;
}
class Quote {
    static int run(String suffix) {
        return ("order:" + suffix).units;
    }
}

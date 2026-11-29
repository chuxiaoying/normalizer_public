class CanonicalArray {
    static int sized(boolean priority) {
        char[] units = { 'A', priority ? '\uffff' : 'B' };
        int total = 0;
        for (int unit : units) total += unit;
        return total;
    }
}

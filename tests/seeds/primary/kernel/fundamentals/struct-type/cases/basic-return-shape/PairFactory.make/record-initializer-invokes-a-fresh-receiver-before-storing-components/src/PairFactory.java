class BundleRate {
    int charge(int units) { return units * 2 + 1; }
}
record Pair(int left, int right) {
    Pair(int left, int right) {
        int adjusted = left < 0 ? 0 : new BundleRate().charge(left);
        this.left = adjusted;
        this.right = right;
    }
}
class PairFactory {
    static Pair make(boolean rush) { return new Pair(rush ? 5 : -4, 3); }
}

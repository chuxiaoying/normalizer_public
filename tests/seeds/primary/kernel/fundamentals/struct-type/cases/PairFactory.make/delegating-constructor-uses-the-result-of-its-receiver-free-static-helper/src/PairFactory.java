class Pair {
    int left;
    int right;
    Pair(boolean priority) { this(weight(priority), 3); }
    Pair(int left, int right) { this.left = left; this.right = right; }
    private static int weight(boolean priority) { return priority ? 7 : 2; }
}
class PairFactory {
    static Pair make(boolean priority) { return new Pair(priority); }
}

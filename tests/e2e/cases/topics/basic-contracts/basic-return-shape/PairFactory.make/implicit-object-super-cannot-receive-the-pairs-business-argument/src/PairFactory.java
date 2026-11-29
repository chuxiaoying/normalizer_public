class Pair {
    int left;
    int right;
    Pair(int initial) {
        super(initial);
        this.left = initial;
        this.right = initial + 1;
    }
}
class PairFactory {
    static Pair make(boolean bulk) {
        return new Pair(bulk ? 8 : 3);
    }
}

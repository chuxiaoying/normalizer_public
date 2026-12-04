class Stop extends RuntimeException {}
class AliasCollection {
    static int index() { throw new Stop(); }
    static int total(int[] values) {
        return values[index()];
    }
}

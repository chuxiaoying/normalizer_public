class Stop extends RuntimeException {}
class AliasCollection {
    static int index() { throw new Stop(); }
    static int total(int[] values) {
        try {
            return values[index()];
        } catch (Stop ignored) {
            return 17;
        }
    }
}

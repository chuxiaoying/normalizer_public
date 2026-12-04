import normalizer.intrinsics.N;

record Row(int itemId) {}
record Placeholder(int itemId) {}

class Batch {
    static int firstId(boolean attempt, @N.Nullable Row[] rows) {
        if (!attempt) return 7;
        Object[] view = rows;
        view[0] = new Placeholder(37);
        return 99;
    }
}

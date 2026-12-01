import normalizer.intrinsics.N;
class Bill { int id; }
class Namesake {
    static boolean tableEmpty() {
        Bill[] rows;
        /* @normalizer-ir rows = from bills as b yield { id: b.id } */
        @N.Nullable Bill selected;
        /* @normalizer-ir selected = first from rows as b order by b.id yield b else null */
        return selected == null;
    }
    static int run(int[] bills) {
        boolean empty = tableEmpty();
        if (empty | (bills.length == 0)) {
            throw new IllegalArgumentException();
        }
        return bills.length;
    }
}

import normalizer.intrinsics.N;
class Bill { int id; }
class Namesake {
    static boolean tableEmpty() {
        Bill[] rows;
        /* @normalizer-ir rows = from value as b yield { id: b.id } */
        @N.Nullable Bill selected;
        /* @normalizer-ir selected = first from rows as b order by b.id yield b else null */
        return selected == null;
    }
    static int run(int[] value) {
        boolean empty = tableEmpty();
        boolean laterEmpty = tableEmpty();
        if ((laterEmpty | (value.length == 0)) | empty) {
            throw new IllegalArgumentException();
        }
        return value.length;
    }
}

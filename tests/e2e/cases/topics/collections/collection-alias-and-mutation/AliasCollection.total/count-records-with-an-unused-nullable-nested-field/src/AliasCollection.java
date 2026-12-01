import normalizer.intrinsics.N;

class Ticket { int id; }
class Review { int id; @N.Nullable Ticket ticket; }

class AliasCollection {
    static int total(Review[] reviews, int next, int[] values) {
        values[0] = next;
        int count;
        /* @normalizer-ir count = count from reviews as review */
        return count;
    }
}

import normalizer.intrinsics.N;

class Box { int value; boolean ready; }
class Decision {
    static int choose(@N.Nullable Box b) {
        if (b == null || b.value == 5) return 2;
        if (b.value == 9) return 3;
        return 7;
    }
}

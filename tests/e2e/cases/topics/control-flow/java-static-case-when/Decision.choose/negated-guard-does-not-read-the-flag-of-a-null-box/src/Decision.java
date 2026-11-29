import normalizer.intrinsics.N;

class Box { boolean active; }
class Decision {
    static int choose(@N.Nullable Box box) {
        if (!(box == null || box.active)) return 5;
        if (box == null) return 3;
        return 9;
    }
}

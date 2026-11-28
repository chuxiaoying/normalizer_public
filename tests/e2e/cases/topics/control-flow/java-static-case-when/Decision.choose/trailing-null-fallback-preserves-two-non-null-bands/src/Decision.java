import normalizer.intrinsics.N;

class Box { int value; }
class Decision {
    static int choose(@N.Nullable Box box) {
        if (box != null && box.value >= 8) return 5;
        if (box != null && box.value < 2) return 9;
        if (box != null) return 7;
        return 3;
    }
}

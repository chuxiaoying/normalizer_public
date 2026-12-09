import normalizer.intrinsics.N;

class Box { int value; }

class Decision {
    static int choose(@N.Nullable Box initial, @N.Nullable Box replacement) {
        Box selected = initial;
        if (selected == null) return 7;
        selected = replacement;
        return selected.value;
    }
}

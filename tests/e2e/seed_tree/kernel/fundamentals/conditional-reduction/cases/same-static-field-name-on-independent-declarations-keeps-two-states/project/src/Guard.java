import normalizer.intrinsics.N;

class Guard {
    static int allowed() {
        return Left.bump() + Right.bump();
    }
}

class Left {
    @N.EntryState static int counter;
    static int bump() { return ++counter; }
}

class Right {
    @N.EntryState static int counter;
    static int bump() { return ++counter; }
}

import normalizer.intrinsics.N;

class Data {
    int f;
    Data(int f) { this.f = f; }
    int read() { return f; }
}

class NullableData {
    @N.Nullable
    static Data run(@N.Nullable Data d) {
        return d;
    }
}

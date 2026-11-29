import normalizer.intrinsics.N;
class Service {
    @N.Nullable static final Service INSTANCE = new Service();
    int read(int value) { return value + 1; }
}
class Calculator {
    static int summarize(int value) {
        return Service.INSTANCE.read(value);
    }
}

import normalizer.intrinsics.N;

class GuardedCanonicalFailure {
    static final GuardedCanonicalFailure INSTANCE = new GuardedCanonicalFailure(new Classifier());

    @N.External
    private final Classifier classifier;

    GuardedCanonicalFailure(Classifier classifier) {
        this.classifier = classifier;
    }

    int validate(int code) {
        int rank = classifier.rank(code);
        return rank > 0 ? rank : 0;
    }
}

class Classifier {
    native int rank(int code);
}

import normalizer.intrinsics.N;

class Profile { int value; }

class Holder {
    @N.Nullable Profile child;
}

class OptionalField {
    static Profile hasLabel() {
        Holder holder = new Holder();
        return holder.child;
    }
}

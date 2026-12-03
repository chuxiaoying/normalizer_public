import normalizer.intrinsics.N;

class Label { int id; String status; }

class Review {
    static boolean read(boolean yes, @N.Nullable String memo) {
        @N.Nullable String selected = memo != null || yes ? memo : "ready";
        Label[] labels;
        /* @normalizer-ir labels = from label as l yield { id: l.id, status: l.status } */
        boolean accepted;
        /* @normalizer-ir accepted = first from labels as l order by l.id
           yield l.status == selected else false */
        return accepted;
    }
}

// release.id is an immutable unique primary key.
import normalizer.intrinsics.N;
class ReleaseRow { int id; @N.Nullable String channel; }
class ReleaseFlag { int id; boolean isStable; }
class FirstFlag {
    static boolean earliest() {
        ReleaseRow[] releases;
        /* @normalizer-ir releases = from release as r yield { id: r.id, channel: r.channel } */
        ReleaseFlag[] flags;
        /* @normalizer-ir flags = from releases as r yield { id: r.id, isStable: r.channel == "stable" } */
        @N.Nullable ReleaseFlag newest;
        /* @normalizer-ir newest = first from flags as r order by r.id yield r else null */
        return newest == null ? false : newest.isStable;
    }
}

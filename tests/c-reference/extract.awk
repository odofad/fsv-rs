# Prints the named functions from a fsv source file, unchanged: the line
# with the return type, the line that starts with the name, and every
# line up to the closing brace in column one. With defines=1 it first
# prints the file's own #define lines, also unchanged.
#   awk -v names="field_distance camera_init" -v defines=1 -f extract.awk camera.c
BEGIN { n = split(names, want, " "); for (i = 1; i <= n; i++) wanted[want[i]] = 1 }
defines && /^#define/ { print "#line " NR " \"upstream/camera.c\""; print; next }
{
	if (!copying) {
		name = $0
		sub(/\(.*/, "", name)
		if (name in wanted && $0 ~ /^[a-z_]+\(/) {
			print "#line " NR - 1 " \"upstream/camera.c\""
			print prev
			copying = 1
			found[name] = 1
		}
	}
	if (copying) {
		print
		if ($0 ~ /^}/) { copying = 0; print "" }
	}
	prev = $0
}
END { for (w in wanted) if (!(w in found)) { print "missing function " w > "/dev/stderr"; exit 1 } }

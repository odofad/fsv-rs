/* fsv-rs C reference harness.
 * Copyright (C) 2026 odofad
 * LGPL-3.0-or-later. See COPYING.LESSER and COPYING at the top of fsv-rs.
 *
 * Builds each tree in fixtures.txt the way fsv's scanner would, runs
 * upstream geometry.c on it in MapV and TreeV, and prints the numbers the
 * port is checked against. geometry.c is included unchanged, so its
 * static functions and variables are visible here. The two camera.c
 * functions it needs are cut out of the pinned file by the Makefile,
 * also unchanged. Nothing here computes geometry itself.
 *
 * Output: one record per line, space separated, numbers to 6 places.
 * See README.md for the record types. */

#include "geometry.c"
#include "record.h"

#include <errno.h>


/**** Stand-ins for the rest of fsv ****************/

struct Globals globals;

static union AnyCamera the_camera;
Camera *camera = (Camera *)&the_camera;

/* Directories the fixture marks open (or half) */
static GHashTable *expanded_set = NULL;

boolean dirtree_entry_expanded( GNode *dnode ) { return g_hash_table_contains( expanded_set, dnode ); }
boolean about( AboutMesg mesg ) { (void)mesg; return FALSE; }
void color_assign_recursive( GNode *dnode ) { (void)dnode; }
void morph_break( double *var ) { (void)var; }
/* A camera pan lands at once: the reference wants where it comes to rest */
void morph( double *var, MorphType type, double target_value, double duration ) { (void)type; (void)duration; *var = target_value; }
double ogl_aspect_ratio( void ) { return 1.0; }
boolean camera_moving( void ) { return FALSE; }
void camera_pan_break( void ) { }
void camera_look_at_full( GNode *node, MorphType mtype, double pan_time_override ) { (void)node; (void)mtype; (void)pan_time_override; }
void *xmalloc( size_t size ) { void *p = calloc( 1, size ); if (p == NULL) abort( ); return p; }
void xfree( void *block ) { free( block ); }

/* camera.c's own constants, field_distance, camera_init and the MapV and
 * TreeV look-at functions with their helpers, cut out unchanged by the
 * Makefile */
#include "camera_part.c"


/**** Labels ****************/

/* Labels are printed as they are drawn. The current node is the one
 * being labelled, found from its name in the parent being walked. */
static FILE *out = NULL;
static GHashTable *path_of = NULL;	/* GNode* -> full path */
static GHashTable *node_by_name = NULL;	/* const char* name pointer -> GNode* */

static const char *
label_path( const char *text )
{
	GNode *node = g_hash_table_lookup( node_by_name, text );
	return node != NULL ? g_hash_table_lookup( path_of, node ) : "?";
}

void text_pre( void ) { }
void text_post( void ) { }

void
text_draw_straight( const char *text, const XYZvec *pos, const XYvec *dims )
{
	double w[3];

	rec_to_world( pos->x, pos->y, pos->z, w );
	fprintf( out, "mapv_label %s %.6f %.6f %.6f %.6f %.6f %.6f %.6f %.6f\n", label_path( text ), pos->x, pos->y, pos->z, dims->x, dims->y, w[0], w[1], w[2] );
}

void
text_draw_straight_rotated( const char *text, const RTZvec *pos, const XYvec *dims )
{
	double w[3];

	rec_to_world( pos->r * cos( RAD(pos->theta) ), pos->r * sin( RAD(pos->theta) ), pos->z, w );
	fprintf( out, "treev_label_leaf %s %.6f %.6f %.6f %.6f %.6f %.6f %.6f %.6f\n", label_path( text ), pos->r, pos->theta, pos->z, dims->x, dims->y, w[0], w[1], w[2] );
}

void
text_draw_curved( const char *text, const RTZvec *pos, const RTvec *dims )
{
	double w[3];

	rec_to_world( pos->r * cos( RAD(pos->theta) ), pos->r * sin( RAD(pos->theta) ), pos->z, w );
	fprintf( out, "treev_label_platform %s %.6f %.6f %.6f %.6f %.6f %.6f %.6f %.6f\n", label_path( text ), pos->r, pos->theta, pos->z, dims->r, dims->theta, w[0], w[1], w[2] );
}


/**** Fixtures ****************/

static unsigned int next_id = 1;

static GNode *
new_node( NodeType type, const char *name, int64 size )
{
	NodeDesc *desc;

	if (type == NODE_DIRECTORY || type == NODE_METANODE)
		desc = (NodeDesc *)xmalloc( sizeof(DirNodeDesc) );
	else
		desc = (NodeDesc *)xmalloc( sizeof(NodeDesc) );
	desc->type = type;
	desc->id = next_id++;
	desc->name = g_strdup( name );
	desc->size = size;
	return g_node_new( desc );
}

/* subtree.size, as scanfs.c leaves it: everything below, not the node */
static int64
fill_subtree( GNode *node )
{
	GNode *child;
	int64 total = 0;

	for (child = node->children; child != NULL; child = child->next)
		total += NODE_DESC(child)->size + fill_subtree( child );
	if (NODE_IS_DIR(node) || NODE_IS_METANODE(node))
		DIR_NODE_DESC(node)->subtree.size = total;
	return total;
}

static void
fail( const char *what, int line )
{
	fprintf( stderr, "fixtures.txt:%d: %s\n", line, what );
	exit( 1 );
}

/* Reads the next fixture. Returns its name, or NULL at the end.
 * half_dirs collects the directories to set to deployment 0.5. */
static char *
read_fixture( FILE *in, int *line_no, GList **half_dirs )
{
	char line[512], kind[16], name[256], state[16];
	char *fixture = NULL;
	GNode *stack[64];
	long long size;
	int depth, n;

	globals.fstree = new_node( NODE_METANODE, "", 0 );
	stack[0] = globals.fstree;
	g_hash_table_remove_all( expanded_set );
	g_hash_table_remove_all( path_of );
	g_hash_table_remove_all( node_by_name );
	*half_dirs = NULL;

	while (fgets( line, sizeof(line), in ) != NULL) {
		++*line_no;
		line[strcspn( line, "\n" )] = '\0';
		if (line[0] == '#')
			continue;
		if (line[0] == '\0') {
			if (fixture != NULL)
				break;
			continue;
		}
		if (strncmp( line, "fixture ", 8 ) == 0) {
			fixture = g_strdup( line + 8 );
			continue;
		}
		if (fixture == NULL)
			fail( "node before any fixture line", *line_no );

		for (depth = 0; line[depth] == ' '; depth++);
		if (depth + 1 >= 64)
			fail( "too deep", *line_no );
		size = 0;
		state[0] = '\0';
		n = sscanf( line + depth, "%15s %255s", kind, name );
		if (n != 2)
			fail( "expected a kind and a name", *line_no );
		if (stack[depth] == NULL)
			fail( "indented under nothing", *line_no );

		GNode *node, *parent = stack[depth];
		const char *parent_path = g_hash_table_lookup( path_of, parent );
		if (strcmp( kind, "dir" ) == 0) {
			if (sscanf( line + depth, "%*s %*s %15s %lld", state, &size ) < 1)
				fail( "dir needs open, closed or half", *line_no );
			node = new_node( NODE_DIRECTORY, name, size );
			if (strcmp( state, "open" ) == 0 || strcmp( state, "half" ) == 0)
				g_hash_table_add( expanded_set, node );
			else if (strcmp( state, "closed" ) != 0)
				fail( "dir state is open, closed or half", *line_no );
			if (strcmp( state, "half" ) == 0)
				*half_dirs = g_list_append( *half_dirs, node );
		}
		else if (strcmp( kind, "file" ) == 0) {
			if (sscanf( line + depth, "%*s %*s %lld", &size ) != 1)
				fail( "file needs a size", *line_no );
			node = new_node( NODE_REGFILE, name, size );
		}
		else
			fail( "kind is dir or file", *line_no );

		g_node_append( parent, node );
		g_hash_table_insert( path_of, node, parent_path != NULL ? g_strdup_printf( "%s/%s", parent_path, name ) : g_strdup( name ) );
		g_hash_table_insert( node_by_name, (gpointer)NODE_DESC(node)->name, node );
		stack[depth + 1] = node;
		stack[depth + 2] = NULL;
	}

	if (fixture == NULL)
		return NULL;
	if (root_dnode == NULL || root_dnode->next != NULL || !NODE_IS_DIR(root_dnode))
		fail( "a fixture is one root directory", *line_no );
	fill_subtree( globals.fstree );
	/* The metanode is always expanded */
	g_hash_table_add( expanded_set, globals.fstree );
	g_hash_table_insert( path_of, globals.fstree, g_strdup( "(meta)" ) );
	globals.current_node = root_dnode;
	return fixture;
}


/**** Output ****************/

static const char *
path( GNode *node )
{
	return g_hash_table_lookup( path_of, node );
}

static void
print_mapv( GNode *node )
{
	GNode *child;

	if (!NODE_IS_METANODE(node)) {
		MapVGeomParams *g = MAPV_GEOM_PARAMS(node);
		fprintf( out, "mapv %s %.6f %.6f %.6f %.6f %.6f\n", path( node ), g->c0.x, g->c0.y, g->c1.x, g->c1.y, g->height );
	}
	for (child = node->children; child != NULL; child = child->next)
		print_mapv( child );
}

/* record is mapv_camera / treev_camera after camera_init, or mapv_view /
 * treev_view after the first camera_look_at( root ) has come to rest */
static void
print_camera( const char *mode, const char *record )
{
	if (strcmp( mode, "mapv" ) == 0) {
		MapVCamera *c = MAPV_CAMERA(camera);
		fprintf( out, "%s %.6f %.6f %.6f %.6f %.6f %.6f %.6f %.6f %.6f\n", record, camera->fov, camera->distance, camera->near_clip, camera->far_clip, camera->theta, camera->phi, c->target.x, c->target.y, c->target.z );
	}
	else {
		TreeVCamera *c = TREEV_CAMERA(camera);
		fprintf( out, "%s %.6f %.6f %.6f %.6f %.6f %.6f %.6f %.6f %.6f\n", record, camera->fov, camera->distance, camera->near_clip, camera->far_clip, camera->theta, camera->phi, c->target.r, c->target.theta, c->target.z );
	}
}

/* Angle of a world point, in degrees, kept within 180 of a reference */
static double
unwrapped_angle( const double *v, double ref )
{
	double a = DEG(atan2( v[1], v[0] ));

	while (a - ref > 180.0)
		a -= 360.0;
	while (ref - a > 180.0)
		a += 360.0;
	return a;
}

static const char *
mode_name( unsigned int mode )
{
	switch (mode) {
		case GL_QUADS: return "quads";
		case GL_QUAD_STRIP: return "quad_strip";
		case GL_TRIANGLES: return "triangles";
		case GL_LINES: return "lines";
		case GL_LINE_STRIP: return "line_strip";
		case GL_LINE_LOOP: return "line_loop";
		case GL_POLYGON: return "polygon";
		default: return "other";
	}
}

static void
print_treev( GNode *node )
{
	GNode *child;
	int i, k;

	if (NODE_IS_DIR(node) && !geometry_treev_is_leaf( node )) {
		TreeVGeomParams *g = TREEV_GEOM_PARAMS(node);
		fprintf( out, "treev_platform %s %.6f %.6f %.6f %.6f %.6f %.6f %.6f %.6f\n", path( node ), geometry_treev_platform_r0( node ), geometry_treev_platform_theta( node ), g->platform.theta, g->platform.depth, g->platform.arc_width, g->platform.height, g->platform.subtree_arc_width, DIR_NODE_DESC(node)->deployment );
	}

	/* Leaves exist only on an open parent. Children of a closed folder
	 * are not laid out in TreeV; their slots still hold MapV numbers. */
	if (node->parent != NULL && !NODE_IS_METANODE(node->parent) && !geometry_treev_is_leaf( node->parent )) {
		TreeVGeomParams *g = TREEV_GEOM_PARAMS(node);
		/* A closed folder is drawn twice: a flat tile in the parent's
		 * list, and the full block in its own list. Report the block.
		 * Everything else is drawn once, in the parent's list. */
		unsigned int list = (NODE_IS_DIR(node) && geometry_treev_is_leaf( node )) ? DIR_NODE_DESC(node)->a_dlist : DIR_NODE_DESC(node->parent)->a_dlist;
		fprintf( out, "treev_leaf %s %.6f %.6f %.6f\n", path( node ), g->leaf.distance, g->leaf.theta, g->leaf.height );
		/* First four-cornered quad drawn under this node's name in that
		 * list: its top face. Corner 0 is left/front, corner 1 right/front. */
		for (i = 0; i < rec_count; i++) {
			RecPrim *p = &rec_prims[i];
			if (p->name == NODE_DESC(node)->id && p->list == list && p->mode == GL_QUADS && p->nverts == 4) {
				fprintf( out, "treev_top %s", path( node ) );
				for (k = 0; k < 4; k++)
					fprintf( out, " %.6f %.6f", p->v[k][0], p->v[k][1] );
				fprintf( out, " %.6f\n", p->v[0][2] );
				break;
			}
		}
	}

	/* Branch primitives, from this directory's display list B */
	if (NODE_IS_DIR(node) || NODE_IS_METANODE(node)) {
		unsigned int b_list = DIR_NODE_DESC(node)->b_dlist;
		k = 0;
		for (i = 0; b_list != NULL_DLIST && i < rec_count; i++) {
			RecPrim *p = &rec_prims[i];
			double rmin = 1e300, rmax = -1e300, tmin = 1e300, tmax = -1e300, ref;
			int v;
			if (p->list != b_list || p->nverts == 0)
				continue;
			/* Unwrap along the wire, vertex to vertex: an arc can span
			 * more than 180 degrees from its first vertex */
			ref = DEG(atan2( p->v[0][1], p->v[0][0] ));
			for (v = 0; v < p->nverts; v++) {
				double r = hypot( p->v[v][0], p->v[v][1] );
				double t = unwrapped_angle( p->v[v], ref );
				ref = t;
				rmin = MIN(rmin, r);
				rmax = MAX(rmax, r);
				tmin = MIN(tmin, t);
				tmax = MAX(tmax, t);
			}
			fprintf( out, "treev_wire %s %d %s %.6f %.6f %.6f %.6f\n", path( node ), k++, mode_name( p->mode ), rmin, rmax, tmin, tmax );
		}
	}

	for (child = node->children; child != NULL; child = child->next)
		print_treev( child );
}


/**** Main ****************/

static void
run_mapv( void )
{
	globals.fsv_mode = FSV_MAPV;
	geometry_init( FSV_MAPV );
	camera_init( FSV_MAPV, TRUE );
	print_mapv( globals.fstree );
	print_camera( "mapv", "mapv_camera" );
	/* fsv_set_mode: one frame, then camera_look_at_full( root ) */
	mapv_look_at( root_dnode, MORPH_SIGMOID, 4.0 );
	print_camera( "mapv", "mapv_view" );
	rec_reset( );
	mapv_draw_recursive( globals.fstree, MAPV_DRAW_GEOMETRY );
	mapv_draw_recursive( globals.fstree, MAPV_DRAW_LABELS );
}

static void
run_treev( GList *half_dirs )
{
	GList *l;

	globals.fsv_mode = FSV_TREEV;
	geometry_init( FSV_TREEV );
	for (l = half_dirs; l != NULL; l = l->next) {
		DIR_NODE_DESC((GNode *)l->data)->deployment = 0.5;
		geometry_colexp_in_progress( (GNode *)l->data );
	}
	/* fsv sets the camera before the first frame is drawn */
	camera_init( FSV_TREEV, TRUE );
	print_camera( "treev", "treev_camera" );
	fprintf( out, "treev_core %.6f\n", treev_core_radius );
	treev_arrange( FALSE );
	rec_reset( );
	treev_draw_recursive( globals.fstree, NIL, treev_core_radius, TREEV_DRAW_GEOMETRY_WITH_BRANCHES );
	print_treev( globals.fstree );
	/* fsv_set_mode: one frame, then camera_look_at_full( root ) */
	treev_look_at( root_dnode, MORPH_SIGMOID, 4.0 );
	print_camera( "treev", "treev_view" );
	treev_draw_recursive( globals.fstree, NIL, treev_core_radius, TREEV_DRAW_LABELS );
}

int
main( int argc, char **argv )
{
	FILE *in;
	GList *half_dirs;
	char *name;
	int line_no = 0;

	if (argc != 2) {
		fprintf( stderr, "usage: %s fixtures.txt\n", argv[0] );
		return 1;
	}
	in = fopen( argv[1], "r" );
	if (in == NULL) {
		fprintf( stderr, "%s: %s\n", argv[1], strerror( errno ) );
		return 1;
	}
	out = stdout;
	expanded_set = g_hash_table_new( NULL, NULL );
	path_of = g_hash_table_new( NULL, NULL );
	node_by_name = g_hash_table_new( NULL, NULL );
	rec_reset( );

	while ((name = read_fixture( in, &line_no, &half_dirs )) != NULL) {
		fprintf( out, "fixture %s\n", name );
		run_mapv( );
		run_treev( half_dirs );
		fprintf( out, "end\n" );
	}
	fclose( in );
	return 0;
}

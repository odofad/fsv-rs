/* fsv-rs C reference harness.
 * Copyright (C) 2026 odofad
 * LGPL-3.0-or-later. See COPYING.LESSER and COPYING at the top of fsv-rs.
 *
 * Stand-ins for the OpenGL calls upstream geometry.c makes. There is no
 * window and no GL context. The calls that change the model-view matrix
 * do the same arithmetic as OpenGL, and glBegin/glVertex/glEnd record
 * each primitive with its vertices in world coordinates. Everything
 * else does nothing. */

#include <GL/gl.h>
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "record.h"

#define STACK_DEPTH 64
#define MAX_PRIMS 200000

RecPrim *rec_prims = NULL;
int rec_count = 0;

static double stack[STACK_DEPTH][16];	/* column-major, as OpenGL */
static int top = 0;
static GLenum matrix_mode = GL_MODELVIEW;
static unsigned int list_stack[16];
static int list_top = 0;
static unsigned int current_name = 0;
static unsigned int next_list = 1;
static RecPrim *open_prim = NULL;

static void
identity( double *m )
{
	memset( m, 0, 16 * sizeof(double) );
	m[0] = m[5] = m[10] = m[15] = 1.0;
}

/* m = m * b, as glMultMatrix does */
static void
mult( double *m, const double *b )
{
	double r[16];
	int i, j, k;

	for (i = 0; i < 4; i++)
		for (j = 0; j < 4; j++) {
			r[j * 4 + i] = 0.0;
			for (k = 0; k < 4; k++)
				r[j * 4 + i] += m[k * 4 + i] * b[j * 4 + k];
		}
	memcpy( m, r, sizeof(r) );
}

static int
modelview( void )
{
	return matrix_mode == GL_MODELVIEW;
}

void
rec_reset( void )
{
	if (rec_prims == NULL)
		rec_prims = calloc( MAX_PRIMS, sizeof(RecPrim) );
	rec_count = 0;
	top = 0;
	identity( stack[0] );
	matrix_mode = GL_MODELVIEW;
	list_top = 0;
	current_name = 0;
	open_prim = NULL;
}

/* Matrix calls */

void glMatrixMode( GLenum mode ) { matrix_mode = mode; }
void glLoadIdentity( void ) { if (modelview( )) identity( stack[top] ); }
void glLoadMatrixd( const GLdouble *m ) { if (modelview( )) memcpy( stack[top], m, 16 * sizeof(double) ); }

void
glPushMatrix( void )
{
	if (!modelview( ))
		return;
	if (top + 1 >= STACK_DEPTH) {
		fprintf( stderr, "matrix stack overflow\n" );
		exit( 2 );
	}
	memcpy( stack[top + 1], stack[top], 16 * sizeof(double) );
	++top;
}

void
glPopMatrix( void )
{
	if (!modelview( ))
		return;
	if (top == 0) {
		fprintf( stderr, "matrix stack underflow\n" );
		exit( 2 );
	}
	--top;
}

void
glTranslated( GLdouble x, GLdouble y, GLdouble z )
{
	double t[16];

	if (!modelview( ))
		return;
	identity( t );
	t[12] = x;
	t[13] = y;
	t[14] = z;
	mult( stack[top], t );
}

void
glScaled( GLdouble x, GLdouble y, GLdouble z )
{
	double s[16];

	if (!modelview( ))
		return;
	identity( s );
	s[0] = x;
	s[5] = y;
	s[10] = z;
	mult( stack[top], s );
}

void
glRotated( GLdouble angle, GLdouble x, GLdouble y, GLdouble z )
{
	double r[16], len, c, s, k;

	if (!modelview( ))
		return;
	len = sqrt( x * x + y * y + z * z );
	if (len == 0.0)
		return;
	x /= len;
	y /= len;
	z /= len;
	c = cos( angle * M_PI / 180.0 );
	s = sin( angle * M_PI / 180.0 );
	k = 1.0 - c;
	identity( r );
	r[0] = x * x * k + c;
	r[1] = y * x * k + z * s;
	r[2] = x * z * k - y * s;
	r[4] = x * y * k - z * s;
	r[5] = y * y * k + c;
	r[6] = y * z * k + x * s;
	r[8] = x * z * k + y * s;
	r[9] = y * z * k - x * s;
	r[10] = z * z * k + c;
	mult( stack[top], r );
}

void
rec_to_world( double x, double y, double z, double out[3] )
{
	const double *m = stack[top];

	out[0] = m[0] * x + m[4] * y + m[8] * z + m[12];
	out[1] = m[1] * x + m[5] * y + m[9] * z + m[13];
	out[2] = m[2] * x + m[6] * y + m[10] * z + m[14];
}

/* Primitives */

void
glBegin( GLenum mode )
{
	if (rec_count >= MAX_PRIMS) {
		fprintf( stderr, "too many primitives\n" );
		exit( 2 );
	}
	open_prim = &rec_prims[rec_count];
	open_prim->mode = mode;
	open_prim->list = list_top > 0 ? list_stack[list_top - 1] : 0;
	open_prim->name = current_name;
	open_prim->nverts = 0;
}

void
glEnd( void )
{
	if (open_prim != NULL)
		++rec_count;
	open_prim = NULL;
}

void
glVertex3d( GLdouble x, GLdouble y, GLdouble z )
{
	const double *m = stack[top];
	double *v;

	if (open_prim == NULL)
		return;
	if (open_prim->nverts >= REC_MAX_VERTS) {
		fprintf( stderr, "too many vertices in one primitive\n" );
		exit( 2 );
	}
	v = open_prim->v[open_prim->nverts++];
	v[0] = m[0] * x + m[4] * y + m[8] * z + m[12];
	v[1] = m[1] * x + m[5] * y + m[9] * z + m[13];
	v[2] = m[2] * x + m[6] * y + m[10] * z + m[14];
}

void glVertex2d( GLdouble x, GLdouble y ) { glVertex3d( x, y, 0.0 ); }

/* Display lists and names */

GLuint
glGenLists( GLsizei range )
{
	GLuint first = next_list;
	next_list += range;
	return first;
}

void
glNewList( GLuint list, GLenum mode )
{
	(void)mode;
	if (list_top < 16)
		list_stack[list_top++] = list;
}

void glEndList( void ) { if (list_top > 0) --list_top; }
void glLoadName( GLuint name ) { current_name = name; }

/* Calls that change nothing the harness looks at */

void glCallList( GLuint list ) { (void)list; }
void glDeleteLists( GLuint list, GLsizei range ) { (void)list; (void)range; }
void glPushName( GLuint name ) { (void)name; }
void glPopName( void ) { }
void glInitNames( void ) { }
void glColor3f( GLfloat r, GLfloat g, GLfloat b ) { (void)r; (void)g; (void)b; }
void glColor3fv( const GLfloat *v ) { (void)v; }
void glNormal3d( GLdouble x, GLdouble y, GLdouble z ) { (void)x; (void)y; (void)z; }
void glEdgeFlag( GLboolean flag ) { (void)flag; }
void glEnable( GLenum cap ) { (void)cap; }
void glDisable( GLenum cap ) { (void)cap; }
void glDepthFunc( GLenum func ) { (void)func; }
void glDrawBuffer( GLenum mode ) { (void)mode; }
void glReadBuffer( GLenum mode ) { (void)mode; }
void glLineStipple( GLint factor, GLushort pattern ) { (void)factor; (void)pattern; }
void glLineWidth( GLfloat width ) { (void)width; }
void glPolygonMode( GLenum face, GLenum mode ) { (void)face; (void)mode; }
void glFlush( void ) { }
void glRasterPos2i( GLint x, GLint y ) { (void)x; (void)y; }
void glCopyPixels( GLint x, GLint y, GLsizei w, GLsizei h, GLenum type ) { (void)x; (void)y; (void)w; (void)h; (void)type; }
void glFeedbackBuffer( GLsizei size, GLenum type, GLfloat *buffer ) { (void)size; (void)type; (void)buffer; }
GLint glRenderMode( GLenum mode ) { (void)mode; return 0; }
void glFrustum( GLdouble l, GLdouble r, GLdouble b, GLdouble t, GLdouble n, GLdouble f ) { (void)l; (void)r; (void)b; (void)t; (void)n; (void)f; }
void glOrtho( GLdouble l, GLdouble r, GLdouble b, GLdouble t, GLdouble n, GLdouble f ) { (void)l; (void)r; (void)b; (void)t; (void)n; (void)f; }
void glGetDoublev( GLenum pname, GLdouble *params ) { (void)pname; (void)params; }
void glGetIntegerv( GLenum pname, GLint *params ) { (void)pname; (void)params; }
